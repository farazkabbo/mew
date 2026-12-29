// Synthetic sockets and invalid geometry only; no app/window/source is queried.
#include "../MediaPeer.c"
#include <assert.h>
int main(void) {
  int server = socket(AF_INET, SOCK_STREAM, 0);
  assert(server >= 0);
  struct sockaddr_in address = {0};
  address.sin_len = sizeof(address);
  address.sin_family = AF_INET;
  address.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
  assert(bind(server, (struct sockaddr *)&address, sizeof(address)) == 0);
  assert(listen(server, 1) == 0);
  socklen_t length = sizeof(address);
  assert(getsockname(server, (struct sockaddr *)&address, &length) == 0);
  int client = socket(AF_INET, SOCK_STREAM, 0);
  assert(client >= 0);
  assert(connect(client, (struct sockaddr *)&address, sizeof(address)) == 0);
  // Owning a listener is insufficient: the expected process must own the accepted tuple.
  assert(neb_media_tcp_peer(client, getpid()) == 0);
  int accepted = accept(server, NULL, NULL);
  assert(accepted >= 0);
  assert(neb_media_tcp_peer(client, getpid()) == 1);
  assert(neb_media_tcp_peer(-1, getpid()) == 0);
  assert(neb_media_tcp_peer(client, -1) == 0);
  close(client);
  assert(neb_media_tcp_peer(client, getpid()) == 0);
  close(accepted); close(server);
  // These return before AXIsProcessTrusted: no installed-app metadata is read.
  assert(neb_source_single_window(getpid(), NAN, 0, 1, 1) == 0);
  assert(neb_source_single_window(getpid(), 0, 0, INFINITY, 1) == 0);
  assert(neb_source_single_window(getpid(), 0, 0, -1, 1) == 0);
  return 0;
}
