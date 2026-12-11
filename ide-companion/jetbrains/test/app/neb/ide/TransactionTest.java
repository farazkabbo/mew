package app.neb.ide;

import java.io.*;
import java.util.*;

public class TransactionTest {
  static int checks;

  static void ok(boolean b) {
    checks++;
    if (!b) throw new AssertionError();
  }

  static class Fixture extends OutputStream {
    ByteArrayOutputStream pending = new ByteArrayOutputStream();
    ByteArrayInputStream incoming = new ByteArrayInputStream(new byte[0]);
    InputStream input =
        new InputStream() {
          public int read() {
            return incoming.read();
          }
        };
    int hello, ready, result, mutations;
    String failure;
    boolean valid = true;
    boolean applied;
    boolean automatic;

    Fixture(String failure) {
      this.failure = failure;
    }

    public void write(int b) {
      pending.write(b);
    }

    public void flush() throws IOException {
      byte[] framed = pending.toByteArray();
      String raw =
          new String(framed, 4, framed.length - 4, java.nio.charset.StandardCharsets.UTF_8);
      if (raw.contains("\"automatic\":true")) automatic = true;
      Map<String, Object> client = Wire.parse(raw.replace(",\"automatic\":true", ""));
      pending.reset();
      String type = Wire.string(client, "type");
      Map<String, Object> reply = new LinkedHashMap<>(client);
      switch (type) {
        case "hello" -> {
          hello++;
          reply.remove("prepared");
          reply.remove("capturedAtUnixMs");
          reply.remove("ide");
          reply.remove("idePid");
          reply.put("type", "offer");
          reply.put("request", "b41378b6-fbb7-4d46-9eee-feb0414cf38b");
          reply.put("text", "😀\nreplacement");
          reply.put("expiresAtUnixMs", System.currentTimeMillis() + 2000);
          if ("offer-extra".equals(failure)) reply.put("extra", 1L);
          if ("offer-revision".equals(failure)) reply.put("revision", "0".repeat(64));
          if ("offer-expired".equals(failure)) reply.put("expiresAtUnixMs", 0L);
          if ("offer-text".equals(failure)) reply.put("text", "\u0001");
          if ("offer-request".equals(failure)) reply.put("request", "BAD");
          if ("reject".equals(failure)) {
            reply.clear();
            reply.put("type", "reject");
            reply.put("version", 1L);
            reply.put("code", "denied");
          }
        }
        case "ready" -> {
          ready++;
          reply.put("type", "commit");
          reply.put("expiresAtUnixMs", expiry);
          if ("commit-request".equals(failure)) reply.put("request", UUID.randomUUID().toString());
          if ("commit-expired".equals(failure)) reply.put("expiresAtUnixMs", 0L);
          if ("commit-order".equals(failure)) reply.put("type", "offer");
          if ("lost-commit".equals(failure)) {
            incoming = new ByteArrayInputStream(new byte[0]);
            return;
          }
        }
        case "result" -> {
          result++;
          ok(client.get("status").equals(applied ? "applied" : "refused"));
          if ("lost-result".equals(failure)) throw new IOException("uncertain");
          return;
        }
        default -> throw new AssertionError();
      }
      if (reply.containsKey("expiresAtUnixMs") && type.equals("hello"))
        expiry = (Long) reply.get("expiresAtUnixMs");
      ByteArrayOutputStream bytes = new ByteArrayOutputStream();
      Wire.write(bytes, reply);
      incoming = new ByteArrayInputStream(bytes.toByteArray());
    }

    long expiry;

    void run() throws Exception {
      run(false);
    }

    void run(boolean auto) throws Exception {
      Core.Snapshot s = new Core.Snapshot("a😀b", 1, 3, 1);
      Transaction.run(
          input,
          this,
          s,
          123,
          new Transaction.Target() {
            public boolean validate() {
              return valid;
            }

            public boolean apply(String text, long exp, long mono) {
              if ("stale-on-EDT".equals(failure)) return false;
              Core.text(text);
              ok(System.currentTimeMillis() < exp && System.nanoTime() < mono);
              mutations++;
              applied = true;
              return true;
            }
          },
          () -> {},
          auto ? "00000000-0000-4000-8000-000000000001" : null,
          System.currentTimeMillis() - 1000);
    }
  }

  public static void main(String[] args) throws Exception {
    Fixture auto = new Fixture("");
    auto.run(true);
    ok(auto.automatic && auto.mutations == 1 && auto.hello == 1);
    Fixture good = new Fixture("");
    good.run();
    ok(
        !good.automatic
            && good.hello == 1
            && good.ready == 1
            && good.result == 1
            && good.mutations == 1);
    for (String fail :
        List.of(
            "offer-extra",
            "offer-revision",
            "offer-expired",
            "offer-text",
            "offer-request",
            "reject",
            "commit-request",
            "commit-expired",
            "commit-order",
            "lost-commit")) {
      Fixture f = new Fixture(fail);
      boolean failed = false;
      try {
        f.run();
      } catch (Exception e) {
        failed = true;
      }
      ok(failed && f.mutations == 0 && f.hello == 1);
    }
    Fixture stale = new Fixture("stale-on-EDT");
    stale.run();
    ok(stale.mutations == 0 && stale.result == 1);
    Fixture focus = new Fixture("");
    focus.valid = false;
    try {
      focus.run();
      throw new AssertionError();
    } catch (IllegalArgumentException expected) {
      ok(focus.ready == 0 && focus.mutations == 0);
    }
    Fixture uncertain = new Fixture("lost-result");
    try {
      uncertain.run();
      throw new AssertionError();
    } catch (IOException expected) {
      ok(uncertain.mutations == 1 && uncertain.hello == 1 && uncertain.result == 1);
    }
    System.out.println("Two-phase transaction checks passed: " + checks);
  }
}
