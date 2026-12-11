package app.neb.ide;

import java.io.*;
import java.util.*;
import java.util.concurrent.*;

final class Transaction {
  interface Target {
    boolean validate();

    boolean apply(String text, long expiry, long monotonicDeadline);
  }

  static final Set<String> REJECTS =
      Set.of("noPending", "denied", "expired", "changed", "unavailable");

  static void uuid(String id) {
    Core.require(UUID.fromString(id).toString().equals(id));
  }

  static Map<String, Object> base(
      String type, String session, String document, Core.Snapshot snapshot) {
    Map<String, Object> m = new LinkedHashMap<>();
    m.put("type", type);
    m.put("version", 1L);
    m.put("session", session);
    m.put("document", document);
    m.put("revision", snapshot.revision());
    m.put("start", (long) snapshot.start());
    m.put("end", (long) snapshot.end());
    m.put("length", (long) snapshot.source().length());
    return m;
  }

  static void echo(Map<String, Object> m, Map<String, Object> expected) {
    for (var e : expected.entrySet())
      if (!e.getKey().equals("type")) Core.require(e.getValue().equals(m.get(e.getKey())));
  }

  static Map<String, Object> receive(InputStream in) throws IOException {
    var m = Wire.read(in);
    if ("reject".equals(m.get("type"))) {
      Wire.exact(m, "type", "version", "code");
      Core.require(Wire.number(m, "version") == 1 && REJECTS.contains(Wire.string(m, "code")));
      throw new IOException("Neb declined prepared edit");
    }
    return m;
  }

  static boolean run(
      InputStream in,
      OutputStream out,
      Core.Snapshot s,
      long pid,
      Target target,
      Runnable armDeadline)
      throws Exception {
    return run(in, out, s, pid, target, armDeadline, null, 0);
  }

  static boolean run(
      InputStream in,
      OutputStream out,
      Core.Snapshot s,
      long pid,
      Target target,
      Runnable armDeadline,
      String prepared,
      long capturedAtUnixMs)
      throws Exception {
    String session = UUID.randomUUID().toString(), document = UUID.randomUUID().toString();
    var hello = base("hello", session, document, s);
    hello.put("ide", "jetbrains");
    hello.put("idePid", pid);
    if (prepared != null) {
      uuid(prepared);
      hello.put("automatic", true);
      hello.put("prepared", prepared);
      hello.put("capturedAtUnixMs", capturedAtUnixMs);
    }
    Wire.write(out, hello);
    var offer = receive(in);
    long mono = System.nanoTime() + TimeUnit.SECONDS.toNanos(5);
    armDeadline.run();
    Wire.exact(
        offer,
        "type",
        "version",
        "request",
        "session",
        "document",
        "revision",
        "start",
        "end",
        "length",
        "text",
        "expiresAtUnixMs");
    Core.require("offer".equals(offer.get("type")));
    var ready = base("ready", session, document, s);
    echo(offer, ready);
    String request = Wire.string(offer, "request");
    uuid(request);
    ready.put("request", request);
    String text = Wire.string(offer, "text");
    Core.text(text);
    long expires = Wire.number(offer, "expiresAtUnixMs");
    Core.require(
        expires > System.currentTimeMillis()
            && expires <= System.currentTimeMillis() + 120000
            && target.validate()
            && System.nanoTime() < mono);
    Wire.write(out, ready);
    var commit = receive(in);
    Wire.exact(
        commit,
        "type",
        "version",
        "request",
        "session",
        "document",
        "revision",
        "start",
        "end",
        "length",
        "expiresAtUnixMs");
    Core.require("commit".equals(commit.get("type")));
    echo(commit, ready);
    Core.require(
        Wire.number(commit, "expiresAtUnixMs") == expires
            && System.nanoTime() < mono
            && System.currentTimeMillis() < expires);
    boolean applied = target.apply(text, expires, mono);
    Map<String, Object> result = new LinkedHashMap<>();
    result.put("type", "result");
    result.put("version", 1L);
    result.put("request", request);
    result.put("session", session);
    result.put("document", document);
    result.put("status", applied ? "applied" : "refused");
    Wire.write(out, result);
    return applied;
  }
}
