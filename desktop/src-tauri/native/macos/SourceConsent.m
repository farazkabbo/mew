#import <AppKit/AppKit.h>
#import <ApplicationServices/ApplicationServices.h>

#include "source_consent_phase.h"

#include <math.h>
#include <stdatomic.h>
#include <stdint.h>

@interface NebSourceConsent : NSObject {
@public
  atomic_bool invalid;
}
@property(nonatomic) uint64_t token;
@property(nonatomic) NebConsentPhase phase;
@property(nonatomic) NSTimeInterval deadline;
@property(nonatomic, strong) NSRunningApplication *source;
@property(nonatomic, strong) NSRunningApplication *neb;
@property(nonatomic, strong) NSWindow *prompt;
@property(nonatomic) BOOL promptWasKey;
@property(nonatomic) BOOL approved;
@property(nonatomic) AXUIElementRef sourceApp;
@property(nonatomic) AXUIElementRef sourceWindow;
@property(nonatomic) AXUIElementRef sourceControl;
@property(nonatomic) AXObserverRef sourceObserver;
@property(nonatomic, strong) id activationObserver;
@property(nonatomic, strong) id sessionObserver;
@property(nonatomic, strong) id keyObserver;
@property(nonatomic, strong) NSTimer *expiry;
@end

@implementation NebSourceConsent
- (instancetype)init {
  self = [super init];
  if (self) atomic_init(&invalid, false);
  return self;
}
@end

// Access is confined to the AppKit main thread.
static NebSourceConsent *activeConsent;

static BOOL is_live(NebSourceConsent *lease) {
  return lease && lease == activeConsent && !atomic_load(&lease->invalid) &&
         lease.phase != NebConsentInvalid &&
         NSProcessInfo.processInfo.systemUptime < lease.deadline;
}

static BOOL same_process(NSRunningApplication *left, NSRunningApplication *right) {
  return left && right && !left.terminated && !right.terminated &&
         left.processIdentifier == right.processIdentifier && left.launchDate &&
         [left.launchDate isEqualToDate:right.launchDate];
}

static AXUIElementRef copy_element(AXUIElementRef app, CFStringRef attribute) {
  CFTypeRef value = NULL;
  if (AXUIElementCopyAttributeValue(app, attribute, &value) != kAXErrorSuccess ||
      !value || CFGetTypeID(value) != AXUIElementGetTypeID()) {
    if (value) CFRelease(value);
    return NULL;
  }
  return (AXUIElementRef)value;
}

static BOOL same_source_window(NebSourceConsent *lease) {
  AXUIElementRef window = copy_element(lease.sourceApp, kAXFocusedWindowAttribute);
  BOOL same = window && CFEqual(window, lease.sourceWindow);
  if (window) CFRelease(window);
  return same;
}

static BOOL same_source_focus(NebSourceConsent *lease) {
  AXUIElementRef control = copy_element(lease.sourceApp, kAXFocusedUIElementAttribute);
  BOOL same = control && CFEqual(control, lease.sourceControl) && same_source_window(lease);
  if (control) CFRelease(control);
  return same;
}

static BOOL owns_modal_focus(NebSourceConsent *lease) {
  return lease.phase == NebConsentPromptActive && lease.prompt && lease.promptWasKey &&
      NSApp.modalWindow == lease.prompt && NSApp.keyWindow == lease.prompt &&
      same_process(NSWorkspace.sharedWorkspace.frontmostApplication, lease.neb);
}

static BOOL only_source_window(NebSourceConsent *lease) {
  CFTypeRef windows = NULL;
  AXError result = AXUIElementCopyAttributeValue(lease.sourceApp, kAXWindowsAttribute, &windows);
  BOOL same = result == kAXErrorSuccess && windows && CFGetTypeID(windows) == CFArrayGetTypeID() &&
      CFArrayGetCount((CFArrayRef)windows) == 1 &&
      CFEqual(CFArrayGetValueAtIndex((CFArrayRef)windows, 0), lease.sourceWindow);
  if (windows) CFRelease(windows);
  return same;
}

static void source_window_changed(AXObserverRef observer, AXUIElementRef element,
                                  CFStringRef notification, void *context) {
  (void)observer;
  NebSourceConsent *lease = (__bridge NebSourceConsent *)context;
  if (!is_live(lease)) return;
  if (CFEqual(notification, kAXWindowCreatedNotification)) {
    atomic_store(&lease->invalid, true);
    return;
  }
  BOOL controlEvent = CFEqual(notification, kAXFocusedUIElementChangedNotification);
  AXUIElementRef original = controlEvent ? lease.sourceControl : lease.sourceWindow;
  CFTypeRef focused = NULL;
  AXError result = AXUIElementCopyAttributeValue(lease.sourceApp,
      controlEvent ? kAXFocusedUIElementAttribute : kAXFocusedWindowAttribute, &focused);
  BOOL same = result == kAXErrorSuccess && focused && CFEqual(focused, original);
  if (focused) CFRelease(focused);
  // Notification payloads can be delivered after the current AX attribute has changed
  // again. An unrecognized notification target cannot prove the original control.
  BOOL exactEvent = element && CFEqual(element, original);
  BOOL missingAtModal = result == kAXErrorNoValue && element &&
      (exactEvent || CFEqual(element, lease.sourceApp)) && owns_modal_focus(lease) && only_source_window(lease);
  if (!neb_consent_focus_event(same, exactEvent, missingAtModal)) atomic_store(&lease->invalid, true);
}

static void close_lease(NebSourceConsent *lease) {
  if (!lease || lease != activeConsent) return;
  activeConsent = nil;
  atomic_store(&lease->invalid, true);
  if (lease.prompt && NSApp.modalWindow == lease.prompt) [NSApp abortModal];
  [lease.prompt orderOut:nil];
  [lease.expiry invalidate];
  NSNotificationCenter *workspaceCenter = NSWorkspace.sharedWorkspace.notificationCenter;
  if (lease.activationObserver) [workspaceCenter removeObserver:lease.activationObserver];
  if (lease.sessionObserver) [workspaceCenter removeObserver:lease.sessionObserver];
  if (lease.keyObserver) [NSNotificationCenter.defaultCenter removeObserver:lease.keyObserver];
  if (lease.sourceObserver) {
    CFRunLoopSourceRef source = AXObserverGetRunLoopSource(lease.sourceObserver);
    CFRunLoopRemoveSource(CFRunLoopGetMain(), source, kCFRunLoopCommonModes);
    CFRunLoopRemoveSource(CFRunLoopGetMain(), source, (__bridge CFStringRef)NSModalPanelRunLoopMode);
    CFRelease(lease.sourceObserver);
  }
  if (lease.sourceControl) CFRelease(lease.sourceControl);
  lease.sourceControl = NULL;
  if (lease.sourceWindow) CFRelease(lease.sourceWindow);
  if (lease.sourceApp) CFRelease(lease.sourceApp);
  lease.sourceObserver = NULL;
  lease.sourceWindow = NULL;
  lease.sourceApp = NULL;
}

bool neb_source_consent_open(uint64_t token, int32_t pid, double launch, uint32_t timeout_ms) {
  if (!NSThread.isMainThread || !token || activeConsent || NSApp.modalWindow ||
      pid <= 0 || !isfinite(launch) || !timeout_ms || timeout_ms > 30000 || !AXIsProcessTrusted())
    return false;
  NSWorkspace *workspace = NSWorkspace.sharedWorkspace;
  NSRunningApplication *source = workspace.frontmostApplication;
  NSRunningApplication *neb = NSRunningApplication.currentApplication;
  if (!source || source.terminated || !source.launchDate || source.processIdentifier != pid ||
      source.launchDate.timeIntervalSinceReferenceDate != launch || !neb.launchDate ||
      source.processIdentifier == neb.processIdentifier)
    return false;

  NebSourceConsent *lease = [NebSourceConsent new];
  lease.token = token;
  lease.phase = NebConsentOpening;
  lease.deadline = NSProcessInfo.processInfo.systemUptime + (double)timeout_ms / 1000.;
  lease.source = source;
  lease.neb = neb;
  activeConsent = lease;
  lease.sourceApp = AXUIElementCreateApplication(pid);
  if (!lease.sourceApp || AXUIElementSetMessagingTimeout(lease.sourceApp, 0.04f) != kAXErrorSuccess) {
    close_lease(lease);
    return false;
  }
  lease.sourceWindow = copy_element(lease.sourceApp, kAXFocusedWindowAttribute);
  lease.sourceControl = copy_element(lease.sourceApp, kAXFocusedUIElementAttribute);
  AXUIElementRef controlWindow = lease.sourceControl ? copy_element(lease.sourceControl, kAXWindowAttribute) : NULL;
  BOOL bound = controlWindow && lease.sourceWindow && CFEqual(controlWindow, lease.sourceWindow);
  if (controlWindow) CFRelease(controlWindow);
  pid_t owner = 0;
  AXObserverRef observer = NULL;
  if (!bound || AXUIElementGetPid(lease.sourceControl, &owner) != kAXErrorSuccess || owner != pid ||
      AXUIElementGetPid(lease.sourceWindow, &owner) != kAXErrorSuccess ||
      owner != pid || AXObserverCreate(pid, source_window_changed, &observer) != kAXErrorSuccess ||
      !observer) {
    close_lease(lease);
    return false;
  }
  lease.sourceObserver = observer;
  void *context = (__bridge void *)lease;
  if (AXObserverAddNotification(observer, lease.sourceApp, kAXFocusedUIElementChangedNotification,
                                context) != kAXErrorSuccess ||
      AXObserverAddNotification(observer, lease.sourceApp, kAXFocusedWindowChangedNotification,
                                context) != kAXErrorSuccess ||
      AXObserverAddNotification(observer, lease.sourceApp, kAXWindowCreatedNotification,
                                context) != kAXErrorSuccess) {
    close_lease(lease);
    return false;
  }
  CFRunLoopSourceRef runSource = AXObserverGetRunLoopSource(observer);
  CFRunLoopAddSource(CFRunLoopGetMain(), runSource, kCFRunLoopCommonModes);
  CFRunLoopAddSource(CFRunLoopGetMain(), runSource, (__bridge CFStringRef)NSModalPanelRunLoopMode);

  NSNotificationCenter *center = workspace.notificationCenter;
  __weak NebSourceConsent *weakLease = lease;
  lease.activationObserver =
      [center addObserverForName:NSWorkspaceDidActivateApplicationNotification
                          object:workspace
                           queue:nil
                      usingBlock:^(NSNotification *event) {
    NebSourceConsent *thisLease = weakLease;
    if (!thisLease) return;
    if (!NSThread.isMainThread) {
      atomic_store(&thisLease->invalid, true);
      return;
    }
    if (!is_live(thisLease)) return;
    id tagged = event.userInfo[NSWorkspaceApplicationKey];
    NSRunningApplication *app =
        [tagged isKindOfClass:NSRunningApplication.class] ? tagged : nil;
    NebConsentOwner role = NebConsentOther;
    if (same_process(app, thisLease.source)) role = NebConsentOriginal;
    if (same_process(app, thisLease.neb) && thisLease.prompt) role = NebConsentPrompt;
    thisLease.phase = neb_consent_activation(thisLease.phase, role);
  }];
  lease.sessionObserver =
      [center addObserverForName:NSWorkspaceSessionDidResignActiveNotification
                          object:workspace
                           queue:nil
                      usingBlock:^(__unused NSNotification *event) {
    NebSourceConsent *thisLease = weakLease;
    if (thisLease) atomic_store(&thisLease->invalid, true);
  }];
  lease.expiry = [NSTimer timerWithTimeInterval:(double)timeout_ms / 1000.
                                       repeats:NO
                                         block:^(__unused NSTimer *timer) {
    close_lease(weakLease);
  }];
  [NSRunLoop.mainRunLoop addTimer:lease.expiry forMode:NSRunLoopCommonModes];
  [NSRunLoop.mainRunLoop addTimer:lease.expiry forMode:NSModalPanelRunLoopMode];
  if (!lease.activationObserver || !lease.sessionObserver ||
      !same_process(workspace.frontmostApplication, source) || !same_source_focus(lease)) {
    close_lease(lease);
    return false;
  }
  return true;
}

static NSScrollView *source_preview(NSString *excerpt) {
  NSRect bounds = NSMakeRect(0, 0, 420, 190);
  NSScrollView *scroll = [[NSScrollView alloc] initWithFrame:bounds];
  scroll.hasVerticalScroller = YES;
  scroll.borderType = NSBezelBorder;
  NSTextView *text = [[NSTextView alloc] initWithFrame:scroll.contentView.bounds];
  text.editable = NO;
  text.selectable = NO;
  text.richText = NO;
  text.importsGraphics = NO;
  text.font = [NSFont monospacedSystemFontOfSize:12 weight:NSFontWeightRegular];
  text.textContainerInset = NSMakeSize(8, 8);
  text.verticallyResizable = YES;
  text.horizontallyResizable = NO;
  text.autoresizingMask = NSViewWidthSizable;
  text.textContainer.widthTracksTextView = YES;
  text.string = excerpt;
  scroll.documentView = text;
  return scroll;
}

typedef bool (*NebConsentLive)(const void *context);

bool neb_source_consent_present(uint64_t token, const uint8_t *bytes, size_t length,
                                NebConsentLive live, const void *context) {
  if (!NSThread.isMainThread) return false;
  NebSourceConsent *lease = activeConsent;
  NSWorkspace *workspace = NSWorkspace.sharedWorkspace;
  if (lease.token != token || !is_live(lease) || lease.phase != NebConsentOpening ||
      !live || !live(context) || !bytes || length == 0 || length > 6000 || NSApp.modalWindow ||
      !same_process(workspace.frontmostApplication, lease.source) || !same_source_focus(lease))
    return false;
  NSString *excerpt = [[NSString alloc] initWithBytes:bytes length:length encoding:NSUTF8StringEncoding];
  if (!excerpt || excerpt.length == 0 || excerpt.length > 2000) return false;

  NSAlert *alert = [NSAlert new];
  alert.messageText = @"Share this selection for a rewrite?";
  alert.informativeText =
      @"Neb sends the excerpt shown below and your request to its server and AI provider. "
      @"Only this selection is shared. Text already sent cannot be recalled. "
      @"If the source changes, Neb will not apply the replacement. "
      @"Use your editor’s Undo to reverse the replacement.";
  alert.accessoryView = source_preview(excerpt);
  NSButton *cancel = [alert addButtonWithTitle:@"Cancel"];
  NSButton *approve = [alert addButtonWithTitle:@"Share and Rewrite"];
  cancel.keyEquivalent = @"\r";
  approve.keyEquivalent = @"";
  lease.prompt = alert.window;
  lease.prompt.defaultButtonCell = cancel.cell;
  __weak NebSourceConsent *weakLease = lease;
  lease.keyObserver =
      [NSNotificationCenter.defaultCenter addObserverForName:NSWindowDidBecomeKeyNotification
                                                       object:nil
                                                        queue:nil
                                                   usingBlock:^(NSNotification *event) {
    NebSourceConsent *thisLease = weakLease;
    if (!thisLease) return;
    if (!NSThread.isMainThread) {
      atomic_store(&thisLease->invalid, true);
      return;
    }
    if (thisLease.phase == NebConsentOpening || thisLease.phase == NebConsentPromptActive) {
      if (event.object == thisLease.prompt) thisLease.promptWasKey = YES;
      else atomic_store(&thisLease->invalid, true);
    }
  }];
  if (!lease.keyObserver || !is_live(lease)) return false;

  id escapeMonitor = [NSEvent addLocalMonitorForEventsMatchingMask:NSEventMaskKeyDown
                                                          handler:^NSEvent *(NSEvent *event) {
    if (event.window == lease.prompt && event.keyCode == 53 && NSApp.modalWindow == lease.prompt) {
      atomic_store(&lease->invalid, true);
      [NSApp abortModal];
      return nil;
    }
    return event;
  }];
  if (!escapeMonitor) return false;
  __block BOOL nebWasFrontmost = NO;
  NSTimer *watch = [NSTimer timerWithTimeInterval:0.035
                                         repeats:YES
                                           block:^(__unused NSTimer *timer) {
    NSRunningApplication *front = workspace.frontmostApplication;
    BOOL nebFrontmost = same_process(front, lease.neb);
    BOOL expectedOwner = nebFrontmost || (!nebWasFrontmost && same_process(front, lease.source));
    nebWasFrontmost |= nebFrontmost;
    BOOL expectedKeyWindow = !lease.promptWasKey || NSApp.keyWindow == lease.prompt;
    if (!is_live(lease) || !live(context) || !expectedOwner || !expectedKeyWindow) {
      atomic_store(&lease->invalid, true);
      if (NSApp.modalWindow == lease.prompt) [NSApp abortModal];
    }
  }];
  [NSRunLoop.mainRunLoop addTimer:watch forMode:NSModalPanelRunLoopMode];
  [NSApp activate];
  NSModalResponse response = [alert runModal];
  [watch invalidate];
  [NSEvent removeMonitor:escapeMonitor];
  [NSNotificationCenter.defaultCenter removeObserver:lease.keyObserver];
  lease.keyObserver = nil;
  [lease.prompt orderOut:nil];
  alert.accessoryView = nil;
  if (activeConsent != lease || !is_live(lease) || !live(context) || !lease.promptWasKey ||
      !neb_consent_can_confirm(lease.phase) ||
      !same_process(workspace.frontmostApplication, lease.neb))
    return false;

  // Keep the notification journal attached through restoration and the worker's producer check.
  // Returning to the original application alone does not prove that its window/source is current.
  lease.phase = neb_consent_begin_restore(lease.phase);
  [NSApp yieldActivationToApplication:lease.source];
  if (![lease.source activateFromApplication:lease.neb options:0]) return false;
  NSTimeInterval restoreDeadline = MIN(lease.deadline, NSProcessInfo.processInfo.systemUptime + 0.6);
  while (is_live(lease) && live(context) &&
         (lease.phase == NebConsentRestoring ||
          !same_process(workspace.frontmostApplication, lease.source)) &&
         NSProcessInfo.processInfo.systemUptime < restoreDeadline) {
    [NSRunLoop.mainRunLoop runMode:NSDefaultRunLoopMode
                       beforeDate:[NSDate dateWithTimeIntervalSinceNow:0.02]];
  }
  lease.approved = response == NSAlertSecondButtonReturn && is_live(lease) && live(context) &&
         neb_consent_can_send(lease.phase) && same_process(workspace.frontmostApplication, lease.source) &&
         same_source_focus(lease);
  return neb_consent_authorized(lease.phase, lease.approved);
}

bool neb_source_consent_finish(uint64_t token) {
  if (!NSThread.isMainThread) return false;
  NebSourceConsent *lease = activeConsent;
  if (lease.token != token) return false;
  BOOL permitted = is_live(lease) && neb_consent_authorized(lease.phase, lease.approved) &&
      same_process(NSWorkspace.sharedWorkspace.frontmostApplication, lease.source) &&
      same_source_focus(lease) && is_live(lease);
  close_lease(lease);
  return permitted;
}

void neb_source_consent_cancel(uint64_t token) {
  if (NSThread.isMainThread && activeConsent.token == token) close_lease(activeConsent);
}
