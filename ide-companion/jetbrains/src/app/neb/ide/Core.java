package app.neb.ide;

import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.util.HexFormat;

final class Core {
  static void require(boolean b) {
    if (!b) throw new IllegalArgumentException("Prepared edit refused");
  }

  static String digest(String s) {
    try {
      return HexFormat.of()
          .formatHex(
              MessageDigest.getInstance("SHA-256").digest(s.getBytes(StandardCharsets.UTF_8)));
    } catch (Exception e) {
      throw new IllegalStateException(e);
    }
  }

  static void unicode(String s) {
    for (int i = 0; i < s.length(); i++) {
      char c = s.charAt(i);
      if (Character.isHighSurrogate(c)) {
        require(++i < s.length() && Character.isLowSurrogate(s.charAt(i)));
      } else require(!Character.isLowSurrogate(c));
    }
  }

  static void text(String s) {
    unicode(s);
    int n = s.codePointCount(0, s.length());
    require(n >= 1 && n <= 12000);
    s.codePoints().forEach(c -> require(c >= 32 || c == 9 || c == 10 || c == 13));
  }

  record Snapshot(String source, int start, int end, long stamp) {
    Snapshot {
      unicode(source);
      require(source.length() <= 4000000 && start >= 0 && start <= end && end <= source.length());
      require(boundary(source, start) && boundary(source, end));
    }

    String revision() {
      return digest(source);
    }
  }

  static boolean boundary(String s, int i) {
    return i == 0
        || i == s.length()
        || !Character.isHighSurrogate(s.charAt(i - 1))
        || !Character.isLowSurrogate(s.charAt(i));
  }

  record Guard(
      boolean main,
      boolean selected,
      boolean writableLocal,
      boolean focus,
      boolean sameFrame,
      boolean live,
      Snapshot current) {}

  static void apply(Guard g, Snapshot captured, long expires, long now, Runnable mutate) {
    require(
        g.main
            && g.selected
            && g.writableLocal
            && g.focus
            && g.sameFrame
            && g.live
            && g.current.equals(captured)
            && now < expires);
    mutate.run();
  }
}
