//! Compose separately authorized windows; never acquire a raw display or unknown window.
use super::{capture, Monitor, Target};
use crate::screen::image::Pixels;

use super::super::target::Rect;
use crate::screen::{privacy::redact::PixelRect, secret::SecretBytes};
const MAX_WINDOWS: usize = crate::screen::mac::display_policy::MAX_SOURCES;

pub(super) fn bound(monitor: &Monitor, approved: &[Target], primary: &Target) -> bool {
    !approved.is_empty()
        && approved.len() <= MAX_WINDOWS
        && approved.contains(primary)
        && monitor.windows.len() <= 4096
        && monitor
            .windows
            .iter()
            .filter(|w| intersects(w.bounds, monitor.bounds))
            .count()
            <= MAX_WINDOWS
        && approved.iter().enumerate().all(|(i, target)| {
            approved[..i]
                .iter()
                .all(|old| old.window_id != target.window_id)
                && monitor
                    .windows
                    .iter()
                    .filter(|w| w.id == target.window_id)
                    .count()
                    == 1
                && monitor.windows.iter().any(|w| {
                    w.id == target.window_id
                        && w.pid == target.process.pid
                        && w.bounds == target.quartz_points
                        && w.layer == 0
                })
        })
}
fn intersects(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.width && a.x + a.width > b.x && a.y < b.y + b.height && a.y + a.height > b.y
}
/// Authorized edges round inward; black edges round outward, so mixed boundary pixels
/// cannot expose an unverified neighboring context on fractional or mixed-scale displays.
fn region(rect: Rect, area: Rect, width: u32, height: u32, safe: bool) -> PixelRect {
    let low = |v: f64, limit: u32| {
        if safe { v.ceil() } else { v.floor() }.clamp(0., f64::from(limit)) as u32
    };
    let high = |v: f64, limit: u32| {
        if safe { v.floor() } else { v.ceil() }.clamp(0., f64::from(limit)) as u32
    };
    let mut rect = PixelRect {
        left: low((rect.x - area.x) / area.width * f64::from(width), width),
        top: low((rect.y - area.y) / area.height * f64::from(height), height),
        right: high(
            (rect.x + rect.width - area.x) / area.width * f64::from(width),
            width,
        ),
        bottom: high(
            (rect.y + rect.height - area.y) / area.height * f64::from(height),
            height,
        ),
    };
    if rect.left >= rect.right || rect.top >= rect.bottom {
        rect.right = rect.left;
        rect.bottom = rect.top;
    }
    rect
}
/// Attribute only pixels wholly owned by one approved source in this exact composite.
/// The first intersecting outer region owns the decision, including its black border;
/// a partially intersecting front window must never fall through to a lower source.
pub(crate) fn crop_owner<'a>(
    monitor: &Monitor,
    approved: &'a [Target],
    primary: &Target,
    width: u32,
    height: u32,
    crop: PixelRect,
) -> Option<&'a Target> {
    if !bound(monitor, approved, primary)
        || width == 0
        || height == 0
        || crop.left >= crop.right
        || crop.top >= crop.bottom
        || crop.right > width
        || crop.bottom > height
    {
        return None;
    }
    for window in monitor
        .windows
        .iter()
        .filter(|w| intersects(w.bounds, monitor.bounds))
    {
        let outer = region(window.bounds, monitor.bounds, width, height, false);
        if crop.left >= outer.right
            || crop.right <= outer.left
            || crop.top >= outer.bottom
            || crop.bottom <= outer.top
        {
            continue;
        }
        let owner = approved.iter().find(|t| t.window_id == window.id)?;
        let inner = region(window.bounds, monitor.bounds, width, height, true);
        return (crop.left >= inner.left
            && crop.top >= inner.top
            && crop.right <= inner.right
            && crop.bottom <= inner.bottom)
            .then_some(owner);
    }
    None
}
fn size(
    primary: &Target,
    monitor: &Monitor,
    pixels: &Pixels,
) -> Result<(u32, u32), capture::Error> {
    if !super::valid_frame(pixels) {
        return Err(capture::Error::Invalid);
    }
    let sx = f64::from(pixels.width) / primary.quartz_points.width;
    let sy = f64::from(pixels.height) / primary.quartz_points.height;
    let width = (monitor.bounds.width * sx).ceil();
    let height = (monitor.bounds.height * sy).ceil();
    if !width.is_finite()
        || !height.is_finite()
        || width < 1.
        || height < 1.
        || width > 16384.
        || height > 16384.
        || width * height * 4. > super::MAX_RAW_BYTES as f64
    {
        return Err(capture::Error::TooLarge);
    }
    Ok((width as u32, height as u32))
}
/// Each pixel is acquired from one approved native window, never a raw monitor. Unknown
/// windows paint black in the same z-order; failed sources discard the entire transient canvas.
pub(super) fn capture(
    primary: &Target,
    monitor: &Monitor,
    approved: &[Target],
    guard: &mut dyn FnMut(&Target) -> bool,
    mut acquire: impl FnMut(&Target, &mut dyn FnMut() -> bool) -> Result<Pixels, capture::Error>,
) -> Result<Pixels, capture::Error> {
    if !bound(monitor, approved, primary) {
        return Err(capture::Error::Invalid);
    }
    if !guard(primary) {
        return Err(capture::Error::Cancelled);
    }
    let first = acquire(primary, &mut || guard(primary))?;
    let (width, height) = size(primary, monitor, &first)?;
    let mut first = Some(first);
    let mut used = 0usize;
    let mut data = Vec::new();
    let bytes = width as usize * height as usize * 4;
    data.try_reserve_exact(bytes)
        .map_err(|_| capture::Error::TooLarge)?;
    data.resize(bytes, 0);
    let mut output = Pixels {
        width,
        height,
        channels: 4,
        data: SecretBytes::from_vec(data),
    };
    for window in monitor
        .windows
        .iter()
        .rev()
        .filter(|w| intersects(w.bounds, monitor.bounds))
    {
        let owner = approved.iter().find(|t| t.window_id == window.id);
        if owner.is_some_and(|source| !guard(source)) {
            return Err(capture::Error::Cancelled);
        }
        let outer = region(window.bounds, monitor.bounds, width, height, false);
        // An opaque black backing also prevents transparent approved windows from revealing
        // content from a different source. Only this window's independently acquired RGB follows.
        for y in outer.top..outer.bottom {
            let start = ((y * width + outer.left) * 4) as usize;
            let end = ((y * width + outer.right) * 4) as usize;
            output.data.as_mut_slice()[start..end].fill(0);
        }
        let Some(owner) = owner else {
            continue;
        };
        let source = if owner == primary {
            first.take().ok_or(capture::Error::Invalid)?
        } else {
            acquire(owner, &mut || guard(owner))?
        };
        if !super::valid_frame(&source) {
            return Err(capture::Error::Invalid);
        }
        used = used
            .checked_add(source.data.len())
            .ok_or(capture::Error::TooLarge)?;
        if used > super::MAX_RAW_BYTES {
            return Err(capture::Error::TooLarge);
        }
        let inner = region(window.bounds, monitor.bounds, width, height, true);
        for y in inner.top..inner.bottom {
            for x in inner.left..inner.right {
                let qx = monitor.bounds.x
                    + (f64::from(x) + 0.5) / f64::from(width) * monitor.bounds.width;
                let qy = monitor.bounds.y
                    + (f64::from(y) + 0.5) / f64::from(height) * monitor.bounds.height;
                let sx = ((qx - window.bounds.x) / window.bounds.width * f64::from(source.width))
                    .floor() as u32;
                let sy = ((qy - window.bounds.y) / window.bounds.height * f64::from(source.height))
                    .floor() as u32;
                if sx >= source.width || sy >= source.height {
                    return Err(capture::Error::Invalid);
                }
                let from = ((sy * source.width + sx) * 4) as usize;
                let to = ((y * width + x) * 4) as usize;
                let pixel = &source.data.as_slice()[from..from + 4];
                for (channel, value) in pixel.iter().take(3).enumerate() {
                    output.data.as_mut_slice()[to + channel] = (*value).min(pixel[3]);
                }
            }
        }
        if !guard(owner) {
            return Err(capture::Error::Cancelled);
        }
    }
    if !guard(primary) {
        return Err(capture::Error::Cancelled);
    }
    // Set alpha once after composition; bulk blackout rows can then use a bounded memset
    // instead of visiting every channel repeatedly for overlapping unknown windows.
    for pixel in output.data.as_mut_slice().as_chunks_mut::<4>().0 {
        pixel[3] = 255;
    }
    Ok(output)
}

/// Geometry-only blackout map for OCR/provenance, identical to the compositor's z-order.
/// Merge adjacent row runs to bound metadata size rather than emit one rectangle per pixel.
pub(super) fn masks(
    monitor: &Monitor,
    approved: &[Target],
    width: u32,
    height: u32,
) -> Result<Vec<PixelRect>, super::Error> {
    use std::collections::BTreeMap;
    let count = (width as usize)
        .checked_mul(height as usize)
        .filter(|n| *n <= super::MAX_RAW_BYTES / 4)
        .ok_or(super::Error::InvalidFrame)?;
    let mut hidden = vec![true; count];
    for window in monitor
        .windows
        .iter()
        .rev()
        .filter(|w| intersects(w.bounds, monitor.bounds))
    {
        let outer = region(window.bounds, monitor.bounds, width, height, false);
        for y in outer.top..outer.bottom {
            hidden[(y * width + outer.left) as usize..(y * width + outer.right) as usize]
                .fill(true);
        }
        if approved.iter().any(|t| t.window_id == window.id) {
            let inner = region(window.bounds, monitor.bounds, width, height, true);
            for y in inner.top..inner.bottom {
                hidden[(y * width + inner.left) as usize..(y * width + inner.right) as usize]
                    .fill(false);
            }
        }
    }
    let mut result: Vec<PixelRect> = Vec::new();
    let mut previous: BTreeMap<(u32, u32), usize> = BTreeMap::new();
    for y in 0..height {
        let mut next = BTreeMap::new();
        let mut x = 0;
        while x < width {
            if !hidden[(y * width + x) as usize] {
                x += 1;
                continue;
            }
            let left = x;
            while x < width && hidden[(y * width + x) as usize] {
                x += 1;
            }
            let index = if let Some(&index) = previous.get(&(left, x)) {
                result[index].bottom = y + 1;
                index
            } else {
                if result.len() >= 4096 {
                    return Err(super::Error::InvalidFrame);
                }
                result.push(PixelRect {
                    left,
                    top: y,
                    right: x,
                    bottom: y + 1,
                });
                result.len() - 1
            };
            next.insert((left, x), index);
        }
        previous = next;
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen::{
        mac::{pipeline::VisibleWindow, privacy::ProcessIdentity, target::Rect},
        secret::SecretBytes,
    };
    fn target(id: u32, x: f64) -> Target {
        Target {
            window_id: id,
            process: ProcessIdentity {
                pid: id as i32 + 100,
                bundle_id: "com.apple.TextEdit".into(),
                launch_time_bits: 1000f64.to_bits(),
            },
            quartz_points: Rect::new(x, 0., 4., 4.).unwrap(),
        }
    }
    fn fixture() -> (Target, Target, Monitor) {
        let primary = target(1, -6.);
        let other = target(2, -10.);
        let windows = vec![
            VisibleWindow {
                id: 9,
                pid: 109,
                bounds: Rect::new(-9., 1., 1., 1.).unwrap(),
                layer: 1,
            },
            VisibleWindow {
                id: 1,
                pid: 101,
                bounds: primary.quartz_points,
                layer: 0,
            },
            VisibleWindow {
                id: 2,
                pid: 102,
                bounds: other.quartz_points,
                layer: 0,
            },
        ];
        (
            primary.clone(),
            other.clone(),
            Monitor {
                id: 8,
                bounds: Rect::new(-10., 0., 8., 4.).unwrap(),
                windows,
                approved: vec![primary.clone(), other.clone()],
            },
        )
    }
    fn pixels(side: u32, color: [u8; 4]) -> Pixels {
        Pixels {
            width: side,
            height: side,
            channels: 4,
            data: SecretBytes::from_vec(color.repeat((side * side) as usize)),
        }
    }
    fn rgb(image: &Pixels, x: u32, y: u32) -> &[u8] {
        let start = ((y * image.width + x) * 4) as usize;
        &image.data.as_slice()[start..start + 3]
    }
    fn crop(left: u32, top: u32, right: u32, bottom: u32) -> PixelRect {
        PixelRect {
            left,
            top,
            right,
            bottom,
        }
    }
    #[test]
    fn crop_owner_refuses_mixed_windows_and_unknown_front_occluders() {
        let (primary, other, monitor) = fixture();
        let approved = [primary.clone(), other.clone()];
        assert_eq!(
            crop_owner(&monitor, &approved, &primary, 8, 4, crop(4, 0, 8, 4)),
            Some(&primary)
        );
        assert_eq!(
            crop_owner(&monitor, &approved, &primary, 8, 4, crop(0, 0, 1, 4)),
            Some(&other)
        );
        assert!(crop_owner(&monitor, &approved, &primary, 8, 4, crop(3, 0, 5, 4)).is_none());
        assert!(crop_owner(&monitor, &approved, &primary, 8, 4, crop(0, 0, 4, 4)).is_none());
        assert!(crop_owner(&monitor, &approved, &primary, 8, 4, crop(1, 1, 2, 2)).is_none());
    }
    #[test]
    fn crop_owner_never_skips_a_partially_intersecting_approved_front_window() {
        let (primary, mut other, mut monitor) = fixture();
        monitor.windows.remove(0);
        other.quartz_points = Rect::new(-8., 0., 4., 4.).unwrap();
        monitor.windows[1].bounds = other.quartz_points;
        let approved = [primary.clone(), other.clone()];
        assert_eq!(
            crop_owner(&monitor, &approved, &primary, 8, 4, crop(4, 0, 6, 4)),
            Some(&primary)
        );
        // Lower window contains this crop, but its right-hand pixels belong to primary.
        assert!(crop_owner(&monitor, &approved, &primary, 8, 4, crop(3, 0, 5, 4)).is_none());
    }
    #[test]
    fn crop_owner_matches_fractional_black_borders_exactly() {
        let (primary, mut other, mut monitor) = fixture();
        monitor.windows.remove(0);
        other.quartz_points = Rect::new(-9.75, 0.25, 3.5, 3.5).unwrap();
        monitor.windows[1].bounds = other.quartz_points;
        let approved = [primary.clone(), other.clone()];
        assert_eq!(
            crop_owner(&monitor, &approved, &primary, 8, 4, crop(1, 1, 3, 3)),
            Some(&other)
        );
        for border in [
            crop(0, 1, 1, 2),
            crop(3, 1, 4, 2),
            crop(1, 0, 2, 1),
            crop(1, 3, 2, 4),
        ] {
            assert!(crop_owner(&monitor, &approved, &primary, 8, 4, border).is_none());
        }
    }
    #[test]
    fn crop_owner_accepts_full_single_source_and_rejects_invalid_crop_or_binding() {
        let (primary, _, mut monitor) = fixture();
        monitor.bounds = primary.quartz_points;
        monitor.windows.retain(|w| w.id == primary.window_id);
        let approved = [primary.clone()];
        assert_eq!(
            crop_owner(&monitor, &approved, &primary, 4, 4, crop(0, 0, 4, 4)),
            Some(&primary)
        );
        for invalid in [
            crop(0, 0, 0, 4),
            crop(0, 2, 4, 2),
            crop(3, 0, 2, 4),
            crop(0, 0, 5, 4),
            crop(0, 0, 4, 5),
        ] {
            assert!(crop_owner(&monitor, &approved, &primary, 4, 4, invalid).is_none());
        }
        assert!(crop_owner(&monitor, &approved, &primary, 0, 4, crop(0, 0, 1, 1)).is_none());
        let mut changed = primary.clone();
        changed.process.pid += 1;
        assert!(crop_owner(&monitor, &[changed], &primary, 4, 4, crop(0, 0, 4, 4)).is_none());
    }
    #[test]
    fn separately_bound_windows_from_one_app_compose_beyond_four_sources() {
        let sources = (1..=8)
            .map(|id| {
                let mut t = target(id, f64::from(id - 1) * 4.);
                t.process.pid = 42;
                t
            })
            .collect::<Vec<_>>();
        let monitor = Monitor {
            id: 1,
            bounds: Rect::new(0., 0., 32., 4.).unwrap(),
            windows: sources
                .iter()
                .map(|t| VisibleWindow {
                    id: t.window_id,
                    pid: t.process.pid,
                    bounds: t.quartz_points,
                    layer: 0,
                })
                .collect(),
            approved: sources.clone(),
        };
        let output = capture(&sources[0], &monitor, &sources, &mut |_| true, |t, _| {
            Ok(pixels(4, [t.window_id as u8, 0, 0, 255]))
        })
        .unwrap();
        assert_eq!((output.width, output.height), (32, 4));
        for id in 1..=8 {
            assert_eq!(rgb(&output, (id - 1) * 4, 0), [id as u8, 0, 0]);
        }
    }

    #[test]
    fn two_verified_windows_survive_and_unknown_front_window_stays_black() {
        let (primary, other, monitor) = fixture();
        let mut acquired = Vec::new();
        let output = capture(
            &primary,
            &monitor,
            &[primary.clone(), other],
            &mut |_| true,
            |target, _| {
                acquired.push(target.window_id);
                Ok(pixels(
                    4,
                    if target.window_id == 1 {
                        [20, 40, 60, 255]
                    } else {
                        [80, 100, 120, 255]
                    },
                ))
            },
        )
        .unwrap();
        assert_eq!((output.width, output.height), (8, 4));
        assert_eq!(rgb(&output, 0, 0), [80, 100, 120]);
        assert_eq!(rgb(&output, 1, 1), [0, 0, 0]);
        assert_eq!(rgb(&output, 6, 2), [20, 40, 60]);
        let approved = vec![primary.clone(), target(2, -10.)];
        let hidden = masks(&monitor, &approved, output.width, output.height).unwrap();
        let masked = |x, y| {
            hidden
                .iter()
                .any(|r| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
        };
        assert!(!masked(0, 0));
        assert!(masked(1, 1));
        assert!(!masked(6, 2));
        acquired.sort();
        assert_eq!(acquired, [1, 2]);
    }
    #[test]
    fn source_change_or_cancellation_never_returns_a_partial_display() {
        let (primary, other, monitor) = fixture();
        assert!(matches!(
            capture(
                &primary,
                &monitor,
                &[primary.clone(), other.clone()],
                &mut |_| true,
                |target, _| {
                    if target.window_id == 2 {
                        Err(capture::Error::ChangedTarget)
                    } else {
                        Ok(pixels(4, [20, 40, 60, 255]))
                    }
                }
            ),
            Err(capture::Error::ChangedTarget)
        ));
        assert!(matches!(
            capture(
                &primary,
                &monitor,
                &[primary.clone(), other],
                &mut |_| false,
                |_, _| panic!("capture after cancellation")
            ),
            Err(capture::Error::Cancelled)
        ));
    }
    #[test]
    fn each_source_scale_is_mapped_into_one_display_coordinate_space() {
        let (primary, other, monitor) = fixture();
        let output = capture(
            &primary,
            &monitor,
            &[primary.clone(), other],
            &mut |_| true,
            |target, _| {
                Ok(pixels(
                    if target.window_id == 1 { 4 } else { 8 },
                    [10, 20, 30, 255],
                ))
            },
        )
        .unwrap();
        assert_eq!((output.width, output.height), (8, 4));
        assert_eq!(rgb(&output, 3, 3), [10, 20, 30]);
        assert_eq!(rgb(&output, 7, 3), [10, 20, 30]);
    }
    #[test]
    fn approved_identity_must_match_exact_inventory_before_any_capture() {
        let (primary, mut other, monitor) = fixture();
        other.process.pid = 999;
        assert!(matches!(
            capture(
                &primary,
                &monitor,
                &[primary.clone(), other],
                &mut |_| true,
                |_, _| panic!("unbound window captured")
            ),
            Err(capture::Error::Invalid)
        ));
    }
    #[test]
    fn subpixel_sources_have_no_visible_pixels_and_do_not_panic() {
        let (primary, mut other, mut monitor) = fixture();
        other.quartz_points = Rect::new(-9.9, 0., 0.2, 4.).unwrap();
        monitor
            .windows
            .iter_mut()
            .find(|w| w.id == other.window_id)
            .unwrap()
            .bounds = other.quartz_points;
        let approved = vec![primary.clone(), other];
        let output = capture(&primary, &monitor, &approved, &mut |_| true, |_, _| {
            Ok(pixels(4, [40, 50, 60, 255]))
        })
        .unwrap();
        let hidden = masks(&monitor, &approved, output.width, output.height).unwrap();
        assert_eq!(rgb(&output, 0, 0), [0, 0, 0]);
        assert!(hidden
            .iter()
            .any(|r| r.left == 0 && r.top == 0 && r.bottom > 0));
    }
}
