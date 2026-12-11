package app.neb.ide;

public class AutomaticStateTest {
  static int checks;

  static void ok(boolean value) {
    checks++;
    if (!value) throw new AssertionError();
  }

  public static void main(String[] args) {
    AutomaticState state = new AutomaticState();
    ok(state.begin() == 0);
    state.enable();
    long first = state.begin();
    ok(first > 0 && state.current(first));
    ok(state.begin() == 0);
    state.disable();
    ok(!state.current(first));
    state.enable();
    long replacement = state.begin();
    ok(replacement > first && state.current(replacement));
    state.finish(first);
    ok(state.current(replacement) && state.begin() == 0);
    state.finish(replacement);
    ok(!state.current(replacement));
    ok(state.begin() > replacement);
    System.out.println("Automatic lifecycle checks passed: " + checks);
  }
}
