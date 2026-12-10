//! Constant role/subrole pairs shared by document capture and focused-metadata checks.
//! Chromium exports these with AXGroup; they do not grant capture or input authority.
//! https://chromium.googlesource.com/chromium/src/+/HEAD/ui/accessibility/platform/ax_platform_node_cocoa.mm
pub(super) fn document_group(role: &str, subrole: Option<&str>) -> bool {
    role == "AXGroup"
        && matches!(
            subrole,
            Some(
                "AXApplicationGroup"
                    | "AXWebApplication"
                    | "AXCodeStyleGroup"
                    | "AXLandmarkMain"
                    | "AXLandmarkNavigation"
                    | "AXLandmarkBanner"
                    | "AXLandmarkComplementary"
                    | "AXLandmarkContentInfo"
                    | "AXLandmarkRegion"
                    | "AXLandmarkSearch"
                    | "AXLandmarkForm"
                    | "AXDocumentArticle"
                    | "AXDocument"
            )
        )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn semantic_subroles_only_match_document_groups() {
        for subrole in [
            "AXLandmarkMain",
            "AXCodeStyleGroup",
            "AXWebApplication",
            "AXDocumentArticle",
        ] {
            assert!(document_group("AXGroup", Some(subrole)));
            assert!(!document_group("AXTextField", Some(subrole)));
        }
        for subrole in [
            None,
            Some("AXSecureTextField"),
            Some("AXUnknown"),
            Some("AXApplicationAlert"),
        ] {
            assert!(!document_group("AXGroup", subrole));
        }
    }
}
