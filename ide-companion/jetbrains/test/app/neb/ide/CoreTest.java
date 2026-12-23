package app.neb.ide;

import java.io.*;
import java.util.*;

public class CoreTest {
  static int checks;

  static void ok(boolean b) {
    checks++;
    if (!b) throw new AssertionError();
  }

  static void denied(Runnable r) {
    boolean fail = false;
    try {
      r.run();
    } catch (RuntimeException e) {
      fail = true;
    }
    ok(fail);
  }

  public static void main(String[] args) throws Exception {
    Core.Snapshot s = new Core.Snapshot("a😀z", 1, 3, 42);
    ok(s.revision().length() == 64);
    denied(() -> new Core.Snapshot("a😀z", 2, 3, 42));
    denied(() -> Core.text("\uD800"));
    denied(() -> Core.text("a\u0001"));
    Core.Guard g = new Core.Guard(true, true, true, true, true, true, s);
    int[] changes = {0};
    Core.apply(g, s, 100, 99, () -> changes[0]++);
    ok(changes[0] == 1);
    denied(() -> Core.apply(g, s, 99, 99, () -> changes[0]++));
    for (int i = 0; i < 6; i++) {
      boolean[] flags = {true, true, true, true, true, true};
      flags[i] = false;
      Core.Guard bad =
          new Core.Guard(flags[0], flags[1], flags[2], flags[3], flags[4], flags[5], s);
      denied(() -> Core.apply(bad, s, 100, 99, () -> changes[0]++));
    }
    for (Core.Snapshot changed :
        List.of(
            new Core.Snapshot("b😀z", 1, 3, 42),
            new Core.Snapshot("a😀z", 0, 3, 42),
            new Core.Snapshot("a😀z", 1, 3, 43)))
      denied(
          () ->
              Core.apply(
                  new Core.Guard(true, true, true, true, true, true, changed),
                  s,
                  100,
                  99,
                  () -> changes[0]++));
    ok(changes[0] == 1);
    var fields = Map.<String, Object>of("type", "hello", "start", 0L, "text", "a\n😀");
    ByteArrayOutputStream out = new ByteArrayOutputStream();
    Wire.write(out, fields);
    ok(Wire.read(new ByteArrayInputStream(out.toByteArray())).equals(fields));
    denied(() -> Wire.parse("{\"a\":1,\"a\":2}"));
    denied(() -> Wire.parse("{\"a\":1.0}"));
    denied(() -> Wire.parse("{\"a\":true}"));
    denied(() -> Wire.parse("{\"a\":01}"));
    denied(() -> Wire.parse("{\"a\":\"\\uD800\"}"));
    try {
      Wire.read(new ByteArrayInputStream(new byte[] {1, 0, 0, 0}));
      throw new AssertionError();
    } catch (IOException expected) {
      checks++;
    }
    System.out.println("Core/transport checks passed: " + checks);
  }
}
