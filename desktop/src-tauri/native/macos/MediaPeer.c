// Public libproc metadata only. Attest the reverse established loopback TCP tuple before
// disclosing a local producer credential. No packet contents, process memory or input.
#include <libproc.h>
#include <netinet/in.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <sys/proc_info.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>

static uint64_t milliseconds(void) {
  struct timespec at;
  if (clock_gettime(CLOCK_MONOTONIC, &at) != 0) return 0;
  return (uint64_t)at.tv_sec * 1000 + (uint64_t)at.tv_nsec / 1000000;
}
int neb_media_tcp_peer(int fd, int pid) {
  struct sockaddr_in local = {0}, remote = {0};
  socklen_t n = sizeof(local), m = sizeof(remote);
  if (fd < 0 || pid <= 0 || getsockname(fd, (struct sockaddr *)&local, &n) != 0 ||
      getpeername(fd, (struct sockaddr *)&remote, &m) != 0 || n != sizeof(local) ||
      m != sizeof(remote) || local.sin_family != AF_INET || remote.sin_family != AF_INET ||
      local.sin_addr.s_addr != htonl(INADDR_LOOPBACK) ||
      remote.sin_addr.s_addr != htonl(INADDR_LOOPBACK)) return 0;
  int size = proc_pidinfo(pid, PROC_PIDLISTFDS, 0, NULL, 0);
  if (size <= 0 || size > (int)(4096 * sizeof(struct proc_fdinfo)) ||
      size % sizeof(struct proc_fdinfo) != 0) return 0;
  // Slack permits a bounded inventory change; a full result is ambiguous and refuses.
  size += 16 * sizeof(struct proc_fdinfo);
  struct proc_fdinfo *fds = calloc(1, (size_t)size);
  if (!fds) return 0;
  int got = proc_pidinfo(pid, PROC_PIDLISTFDS, 0, fds, size);
  uint64_t start = milliseconds();
  int accepted = 0;
  if (got > 0 && got < size && got % sizeof(*fds) == 0 && start != 0) {
    for (int i = 0; i < got / (int)sizeof(*fds); i++) {
      uint64_t now = milliseconds();
      if (now == 0 || now - start > 100) break;
      if (fds[i].proc_fdtype != PROX_FDTYPE_SOCKET) continue;
      struct socket_fdinfo socket = {0};
      if (proc_pidfdinfo(pid, fds[i].proc_fd, PROC_PIDFDSOCKETINFO, &socket,
                         sizeof(socket)) != sizeof(socket)) continue;
      const struct socket_info *info = &socket.psi;
      const struct tcp_sockinfo *tcp = &info->soi_proto.pri_tcp;
      const struct in_sockinfo *ip = &tcp->tcpsi_ini;
      if (info->soi_family == AF_INET && info->soi_kind == SOCKINFO_TCP &&
          info->soi_type == SOCK_STREAM && tcp->tcpsi_state == TSI_S_ESTABLISHED &&
          ip->insi_lport == remote.sin_port && ip->insi_fport == local.sin_port &&
          ip->insi_laddr.ina_46.i46a_addr4.s_addr == remote.sin_addr.s_addr &&
          ip->insi_faddr.ina_46.i46a_addr4.s_addr == local.sin_addr.s_addr) {
        accepted = 1;
        break;
      }
    }
  }
  free(fds);
  return accepted;
}

#include <ApplicationServices/ApplicationServices.h>
#include <math.h>
// A source companion must not select an editor in a hidden sibling workspace. AXWindows
// includes minimized/offscreen windows, unlike the visible CG inventory. No text is read.
int neb_source_single_window(int pid, double x, double y, double width, double height) {
  if (pid <= 0 || !isfinite(x) || !isfinite(y) || !isfinite(width) || !isfinite(height) ||
      width <= 0 || height <= 0 || !AXIsProcessTrusted()) return 0;
  AXUIElementRef app = AXUIElementCreateApplication(pid);
  if (!app) return 0;
  AXUIElementSetMessagingTimeout(app, 0.025f);
  CFTypeRef windows = NULL, focused = NULL, position = NULL, size = NULL;
  CFTypeRef role = NULL, subrole = NULL, modal = NULL, minimized = NULL;
  CFTypeRef field = NULL, field_role = NULL, field_subrole = NULL;
  int ok = 0;
  if (AXUIElementCopyAttributeValue(app, kAXWindowsAttribute, &windows) != kAXErrorSuccess ||
      !windows || CFGetTypeID(windows) != CFArrayGetTypeID() || CFArrayGetCount(windows) != 1 ||
      AXUIElementCopyAttributeValue(app, kAXFocusedWindowAttribute, &focused) != kAXErrorSuccess ||
      !focused || CFGetTypeID(focused) != AXUIElementGetTypeID() ||
      !CFEqual(focused, CFArrayGetValueAtIndex(windows, 0))) goto done;
  AXUIElementRef window = (AXUIElementRef)focused;
  pid_t owner = 0;
  if (AXUIElementGetPid(window, &owner) != kAXErrorSuccess || owner != pid) goto done;
  AXUIElementSetMessagingTimeout(window, 0.025f);
  if (AXUIElementCopyAttributeValue(window, kAXRoleAttribute, &role) != kAXErrorSuccess ||
      !role || !CFEqual(role, kAXWindowRole) ||
      AXUIElementCopyAttributeValue(window, kAXSubroleAttribute, &subrole) != kAXErrorSuccess ||
      !subrole || !CFEqual(subrole, kAXStandardWindowSubrole) ||
      AXUIElementCopyAttributeValue(window, kAXModalAttribute, &modal) != kAXErrorSuccess ||
      !modal || CFGetTypeID(modal) != CFBooleanGetTypeID() || CFBooleanGetValue(modal) ||
      AXUIElementCopyAttributeValue(window, kAXMinimizedAttribute, &minimized) != kAXErrorSuccess ||
      !minimized || CFGetTypeID(minimized) != CFBooleanGetTypeID() || CFBooleanGetValue(minimized) ||
      AXUIElementCopyAttributeValue(window, kAXPositionAttribute, &position) != kAXErrorSuccess ||
      AXUIElementCopyAttributeValue(window, kAXSizeAttribute, &size) != kAXErrorSuccess ||
      !position || !size || CFGetTypeID(position) != AXValueGetTypeID() ||
      CFGetTypeID(size) != AXValueGetTypeID()) goto done;
  CGPoint point; CGSize extent;
  if (!AXValueGetValue((AXValueRef)position, kAXValueCGPointType, &point) ||
      !AXValueGetValue((AXValueRef)size, kAXValueCGSizeType, &extent) ||
      !isfinite(point.x) || !isfinite(point.y) || !isfinite(extent.width) ||
      !isfinite(extent.height) || extent.width <= 0 || extent.height <= 0 ||
      fabs(point.x - x) > 0.5 || fabs(point.y - y) > 0.5 ||
      fabs(extent.width - width) > 0.5 || fabs(extent.height - height) > 0.5) goto done;
  if (AXUIElementCopyAttributeValue(app, kAXFocusedUIElementAttribute, &field) != kAXErrorSuccess ||
      !field || CFGetTypeID(field) != AXUIElementGetTypeID() ||
      AXUIElementGetPid((AXUIElementRef)field, &owner) != kAXErrorSuccess || owner != pid ||
      AXUIElementCopyAttributeValue((AXUIElementRef)field, kAXRoleAttribute, &field_role) != kAXErrorSuccess ||
      !field_role || !CFEqual(field_role, kAXTextAreaRole)) goto done;
  AXError error = AXUIElementCopyAttributeValue((AXUIElementRef)field, kAXSubroleAttribute, &field_subrole);
  if (error != kAXErrorNoValue && error != kAXErrorAttributeUnsupported && error != kAXErrorSuccess) goto done;
  if (field_subrole && (!CFEqual(field_subrole, kAXUnknownSubrole))) goto done;
  ok = 1;
done:
  if (field_subrole) CFRelease(field_subrole);
  if (field_role) CFRelease(field_role);
  if (field) CFRelease(field);
  if (minimized) CFRelease(minimized);
  if (modal) CFRelease(modal);
  if (subrole) CFRelease(subrole);
  if (role) CFRelease(role);
  if (size) CFRelease(size);
  if (position) CFRelease(position);
  if (focused) CFRelease(focused);
  if (windows) CFRelease(windows);
  CFRelease(app);
  return ok;
}

// Local document identity only. Caller must already own the single focused source window.
int neb_source_document(int pid, char *output, int capacity) {
  if (pid <= 0 || !output || capacity < 2 || capacity > 4096) return 0;
  AXUIElementRef app = AXUIElementCreateApplication(pid);
  if (!app) return 0;
  AXUIElementSetMessagingTimeout(app, 0.025f);
  CFTypeRef window = NULL, document = NULL;
  int length = 0;
  pid_t owner = 0;
  if (AXUIElementCopyAttributeValue(app, kAXFocusedWindowAttribute, &window) == kAXErrorSuccess && window &&
      CFGetTypeID(window) == AXUIElementGetTypeID() &&
      AXUIElementGetPid((AXUIElementRef)window, &owner) == kAXErrorSuccess && owner == pid) {
    AXUIElementSetMessagingTimeout((AXUIElementRef)window, 0.025f);
    if (AXUIElementCopyAttributeValue((AXUIElementRef)window, kAXDocumentAttribute, &document) == kAXErrorSuccess &&
        document && CFGetTypeID(document) == CFStringGetTypeID() &&
        CFStringGetCString((CFStringRef)document, output, capacity, kCFStringEncodingUTF8)) {
      length = (int)strlen(output);
    }
  }
  if (document) CFRelease(document);
  if (window) CFRelease(window);
  CFRelease(app);
  return length;
}
