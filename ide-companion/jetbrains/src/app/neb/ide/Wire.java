package app.neb.ide;

import java.io.*;
import java.nio.*;
import java.nio.charset.*;
import java.util.*;

final class Wire {
  static final int LIMIT = 131072;

  static Map<String, Object> read(InputStream in) throws IOException {
    byte[] h = in.readNBytes(4);
    if (h.length != 4) throw new EOFException();
    long n = Integer.toUnsignedLong(ByteBuffer.wrap(h).order(ByteOrder.LITTLE_ENDIAN).getInt());
    if (n < 2 || n > LIMIT) throw new IOException("Invalid frame");
    byte[] b = in.readNBytes((int) n);
    if (b.length != n) throw new EOFException();
    try {
      return parse(
          StandardCharsets.UTF_8
              .newDecoder()
              .onMalformedInput(CodingErrorAction.REPORT)
              .decode(ByteBuffer.wrap(b))
              .toString());
    } catch (RuntimeException | CharacterCodingException e) {
      throw new IOException("Invalid frame", e);
    }
  }

  static void write(OutputStream out, Map<String, Object> m) throws IOException {
    StringJoiner j = new StringJoiner(",", "{", "}");
    for (var e : m.entrySet())
      j.add(
          quote(e.getKey())
              + ":"
              + (e.getValue() instanceof String ? quote((String) e.getValue()) : e.getValue()));
    byte[] b = j.toString().getBytes(StandardCharsets.UTF_8);
    if (b.length > LIMIT) throw new IOException("Oversized frame");
    out.write(ByteBuffer.allocate(4).order(ByteOrder.LITTLE_ENDIAN).putInt(b.length).array());
    out.write(b);
    out.flush();
  }

  static String quote(String s) {
    Core.unicode(s);
    StringBuilder b = new StringBuilder("\"");
    for (char c : s.toCharArray()) {
      if (c == '"' || c == '\\') b.append('\\').append(c);
      else if (c < 32) b.append(String.format("\\u%04x", (int) c));
      else b.append(c);
    }
    return b.append('"').toString();
  }

  static Map<String, Object> parse(String s) {
    Parser p = new Parser(s);
    var m = p.object();
    p.ws();
    Core.require(p.i == s.length());
    return m;
  }

  static class Parser {
    String s;
    int i;

    Parser(String s) {
      this.s = s;
    }

    void ws() {
      while (i < s.length() && " \r\n\t".indexOf(s.charAt(i)) >= 0) i++;
    }

    char take() {
      Core.require(i < s.length());
      return s.charAt(i++);
    }

    void expect(char c) {
      ws();
      Core.require(take() == c);
    }

    String str() {
      expect('"');
      StringBuilder b = new StringBuilder();
      while (true) {
        char c = take();
        if (c == '"') break;
        if (c == '\\') {
          char e = take();
          switch (e) {
            case '"', '\\', '/' -> b.append(e);
            case 'b' -> b.append('\b');
            case 'f' -> b.append('\f');
            case 'n' -> b.append('\n');
            case 'r' -> b.append('\r');
            case 't' -> b.append('\t');
            case 'u' -> {
              Core.require(i + 4 <= s.length());
              String hex = s.substring(i, i + 4);
              Core.require(hex.matches("[0-9a-fA-F]{4}"));
              b.append((char) Integer.parseInt(hex, 16));
              i += 4;
            }
            default -> throw new IllegalArgumentException();
          }
        } else {
          Core.require(c >= 32);
          b.append(c);
        }
      }
      String out = b.toString();
      Core.unicode(out);
      return out;
    }

    Map<String, Object> object() {
      expect('{');
      Map<String, Object> m = new LinkedHashMap<>();
      ws();
      if (i < s.length() && s.charAt(i) == '}') {
        i++;
        return m;
      }
      while (true) {
        String k = str();
        expect(':');
        ws();
        Object v;
        if (i < s.length() && s.charAt(i) == '"') v = str();
        else {
          int start = i;
          if (i < s.length() && s.charAt(i) == '-') i++;
          while (i < s.length() && s.charAt(i) >= '0' && s.charAt(i) <= '9') i++;
          String n = s.substring(start, i);
          Core.require(n.matches("-?(0|[1-9][0-9]*)"));
          v = Long.parseLong(n);
        }
        Core.require(!m.containsKey(k));
        m.put(k, v);
        ws();
        char c = take();
        if (c == '}') return m;
        Core.require(c == ',');
      }
    }
  }

  static void exact(Map<String, Object> m, String... keys) {
    Core.require(m.keySet().equals(Set.of(keys)));
  }

  static String string(Map<String, Object> m, String k) {
    Core.require(m.get(k) instanceof String);
    return (String) m.get(k);
  }

  static long number(Map<String, Object> m, String k) {
    Core.require(m.get(k) instanceof Long);
    return (Long) m.get(k);
  }
}
