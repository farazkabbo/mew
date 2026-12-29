/** Safari sendNativeMessage has request/reply semantics, rather than a stdio host process.
 * This bounded virtual port preserves the shared background's ordered request handling.
 */
const ID = /^[0-9a-f]{32}$/;
const MAX_BYTES = 16384 + 256;
function bounded(message) {
  try {
    return new TextEncoder().encode(JSON.stringify(message)).length <= MAX_BYTES;
  } catch {
    return false;
  }
}
// A push is only a bounded wake hint. It never carries wire requests or authority.
function wakeHint(value) {
  if (!value || typeof value !== "object" || Array.isArray(value)) return false;
  let nodes = 0;
  const safe = (item, depth) => {
    if (++nodes > 16 || depth > 3) return false;
    if (typeof item === "string") return item.length <= 128;
    if (item === null || typeof item === "boolean") return true;
    if (typeof item === "number") return Number.isFinite(item);
    if (Array.isArray(item))
      return item.length <= 8 && item.every((entry) => safe(entry, depth + 1));
    if (item && typeof item === "object") {
      const entries = Object.entries(item);
      return (
        entries.length <= 8 &&
        entries.every(([key, entry]) => key.length <= 128 && safe(entry, depth + 1))
      );
    }
    return false;
  };
  return safe(value, 0) && new TextEncoder().encode(JSON.stringify(value)).length <= 256;
}
export function safariNativeRuntime(
  runtime,
  { schedule = setTimeout, cancel = clearTimeout } = {},
) {
  return {
    connectNative(host) {
      let live = true,
        epoch = null,
        profileId = null,
        polling = false,
        wakePending = false,
        pollTimer = null;
      // Apple's containing-app dispatch route requires a real native port. Listen
      // synchronously before the async hello; raw push contents never reach the bridge.
      const wakePort = runtime.connectNative(host);
      const messages = new Set(),
        disconnected = new Set();
      function close(notifyNative = true) {
        if (!live) return;
        live = false;
        cancel(pollTimer);
        try {
          wakePort.disconnect();
        } catch {
          /* Already disconnected. */
        }
        if (notifyNative && epoch)
          void runtime
            .sendNativeMessage(host, { type: "nebSafariDisconnect", epoch })
            .catch(() => undefined);
        for (const listener of disconnected) listener();
      }
      wakePort.onMessage.addListener((hint) => {
        if (!live || !wakeHint(hint)) return;
        cancel(pollTimer);
        if (!epoch || polling) {
          wakePending = true;
          return;
        }
        void poll();
      });
      wakePort.onDisconnect.addListener(() => close(false));
      async function exchange(message) {
        if (!live || !bounded(message)) throw new Error("Safari connection unavailable");
        let timer;
        try {
          const result = await Promise.race([
            runtime.sendNativeMessage(host, message),
            new Promise((_, reject) => {
              timer = schedule(() => reject(new Error("Safari connection timed out")), 2500);
            }),
          ]);
          if (!live || !bounded(result)) throw new Error("Safari connection unavailable");
          return result;
        } finally {
          cancel(timer);
        }
      }
      async function poll() {
        if (!live || !epoch || polling) return;
        polling = true;
        try {
          const reply = await exchange({ type: "nebSafariPoll", epoch });
          if (reply?.epoch !== epoch) throw new Error("Safari connection changed");
          if (
            reply.type === "nebSafariRequest" &&
            reply.message?.type === "request" &&
            reply.message.profileId === profileId
          ) {
            const expires = reply.expiresAtUnixMs;
            if (
              !Number.isSafeInteger(expires) ||
              expires <= Date.now() ||
              expires > Date.now() + 15000
            )
              throw new Error("Safari request expired");
            // Broker absolute deadlines survive OS lookups and suspended background scripts.
            // Disconnect revokes the bridge epoch; serialized controls check the same expiry.
            const expiryTimer = schedule(() => close(), Math.max(0, expires - Date.now()));
            try {
              for (const listener of messages) {
                if (!live || Date.now() >= expires) throw new Error("Safari request expired");
                await listener(reply.message, expires);
              }
            } finally {
              cancel(expiryTimer);
            }
          } else if (reply.type !== "nebSafariIdle")
            throw new Error("Safari connection unavailable");
        } catch {
          close(false);
        } finally {
          polling = false;
          if (live) {
            if (wakePending) {
              wakePending = false;
              void poll();
            } else pollTimer = schedule(() => void poll(), 25);
          }
        }
      }
      return {
        onMessage: { addListener: (listener) => messages.add(listener) },
        onDisconnect: { addListener: (listener) => disconnected.add(listener) },
        disconnect: () => close(),
        async postMessage(message) {
          try {
            if (!epoch) {
              if (!["hello", "pair"].includes(message?.type) || !ID.test(message.profileId ?? ""))
                throw new Error("Invalid Safari greeting");
              const reply = await exchange({ type: "nebSafariConnect", message });
              if (reply?.type !== "nebSafariConnected" || !ID.test(reply.epoch ?? ""))
                throw new Error("Safari connection unavailable");
              epoch = reply.epoch;
              profileId = message.profileId;
              if (wakePending) {
                wakePending = false;
                void poll();
              } else pollTimer = schedule(() => void poll(), 0);
            } else {
              if (message?.type !== "response" || message.profileId !== profileId)
                throw new Error("Invalid Safari response");
              const reply = await exchange({ type: "nebSafariResponse", epoch, message });
              if (reply?.type !== "nebSafariIdle" || reply.epoch !== epoch)
                throw new Error("Safari connection changed");
            }
          } catch (error) {
            close(false);
            throw error;
          }
        },
      };
    },
  };
}
