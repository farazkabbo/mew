// Pure VM tests: never executes osascript, opens a player or requests OS permissions.
const { readFileSync } = require("node:fs");
const vm = require("node:vm");
const assert = require("node:assert/strict");
const { test } = require("node:test");
const script = readFileSync(require("node:path").join(__dirname, "media.js"), "utf8");
function fixture(players = [], onDiscover = () => {}) {
  const commands = [];
  const calls = [];
  function command(pid, name) {
    commands.push([pid, name]);
    const player = players.find((p) => p.pid === pid);
    if (player.commandError) throw { errorNumber: player.commandError };
  }
  const context = {
    ObjC: {
      import(name) {
        assert.equal(name, "AppKit");
      },
    },
    $: {
      NSRunningApplication: {
        runningApplicationsWithBundleIdentifier(id) {
          onDiscover(id);
          const matches = players.filter((p) => p.app === id);
          return {
            count: matches.length,
            objectAtIndex(i) {
              const p = matches[i];
              return {
                processIdentifier: p.pid,
                launchDate: { timeIntervalSince1970: p.launch },
                isTerminated: false,
              };
            },
          };
        },
      },
    },
    Application(pid) {
      assert.equal(typeof pid, "number");
      calls.push(pid);
      const p = players.find((p) => p.pid === pid);
      if (!p) throw Error("gone");
      return {
        playerState() {
          if (p.error) throw { errorNumber: p.error };
          return p.state;
        },
        currentTrack() {
          if (p.entryError) throw { errorNumber: p.entryError };
          return {
            id: () => p.track,
            persistentID: () => p.track,
            name: () => p.title,
            artist: () => p.artist,
            director: () => p.artist,
            location: () => p.source,
            duration: () => p.duration,
            artworkUrl: () => {
              if (!p.artwork) throw Error("absent");
              return p.artwork;
            },
          };
        },
        track: () => p.title,
        artist: () => p.artist,
        trackUrl: () => p.source,
        uniqueID: () => p.track,
        totalTime: () => p.duration,
        currentEntry() {
          if (p.entryError) throw { errorNumber: p.entryError };
          return {
            url: () => p.source,
            title: () => p.title,
            artist: () => p.artist,
            length: () => p.duration,
          };
        },
        pause() {
          command(pid, "pause");
        },
        playing: () => p.state === "playing",
        nameOfCurrentItem: () => p.title,
        pathOfCurrentItem: () => p.source,
        durationOfCurrentItem: () => p.duration,
        playbackShowsMenu: () => Boolean(p.menu),
        play() {
          command(pid, "play_pause");
        },
        next() {
          command(pid, "next");
        },
        previous() {
          command(pid, "previous");
        },
        documents() {
          return (p.documents || []).map((d) => ({
            name: () => d.title,
            file: () => d.file,
            modified: () => Boolean(d.modified),
            duration: () => d.duration,
            dataSize: () => d.size,
            playing: () => d.playing,
            set rate(value) {
              assert.equal(value, 0);
              d.playing = false;
              command(pid, "play_pause");
            },
            play() {
              d.playing = true;
              command(pid, "play_pause");
            },
            stop() {
              throw Error("recording stop must never be invoked");
            },
            pause() {
              throw Error("recording pause must never be invoked");
            },
          }));
        },
        playpause() {
          command(pid, "play_pause");
        },
        nextTrack() {
          command(pid, "next");
        },
        previousTrack() {
          command(pid, "previous");
        },
      };
    },
  };
  vm.createContext(context);
  vm.runInContext(script, context);
  return {
    run(...args) {
      // Single-provider fixture shorthand; production always supplies the exact adapter.
      if (args[0] === "read" && (args.length === 1 || args[1].startsWith("{")))
        args.splice(1, 0, players[0]?.app || "com.spotify.client");
      return JSON.parse(context.run(args));
    },
    commands,
    calls,
  };
}
const spotify = () => ({
  app: "com.spotify.client",
  pid: 12,
  launch: "100.5",
  track: "track-a",
  title: "Song",
  artist: "Artist",
  state: "playing",
});
const music = () => ({ ...spotify(), app: "com.apple.Music", pid: 13 });
test("no running player sends no AppleEvents and never launches", () => {
  const f = fixture();
  assert.equal(f.run("read").now, null);
  assert.deepEqual(f.calls, []);
});
test("metadata selects one playing native player and controls its PID", () => {
  const m = music();
  m.state = "paused";
  const f = fixture([spotify(), m]);
  const selected = f.run("read").now;
  assert.equal(selected.app, "com.spotify.client");
  assert.equal(f.run("control", JSON.stringify(selected), "next").now, null);
  assert.deepEqual(f.commands, [[12, "next"]]);
});
test("separate native providers return their own tracks without cross-player discovery", () => {
  const f = fixture([spotify(), music()]);
  assert.equal(f.run("read", "com.spotify.client").now.app, "com.spotify.client");
  assert.equal(f.run("read", "com.apple.Music").now.app, "com.apple.Music");
});
test("duplicate bundle identity is refused without AppleEvents", () => {
  const f = fixture([spotify(), { ...spotify(), pid: 99 }]);
  assert.equal(f.run("read").error, "ambiguous");
  assert.deepEqual(f.calls, []);
});
test("permission denial and event timeout return truthful errors", () => {
  for (const [code, expected] of [
    [-1743, "denied"],
    [-1744, "denied"],
    [-1712, "timeout"],
  ]) {
    const f = fixture([{ ...spotify(), error: code }]);
    assert.equal(f.run("read").error, expected);
    assert.deepEqual(f.commands, []);
  }
});
test("changed PID, launch, track and playback reject stale control", () => {
  for (const key of ["pid", "launch", "track", "playing"]) {
    const f = fixture([spotify()]);
    const selected = f.run("read").now;
    selected[key] = key === "pid" ? 99 : key === "playing" ? false : "different";
    assert.equal(f.run("control", JSON.stringify(selected), "play_pause").error, "changed");
    assert.deepEqual(f.commands, []);
  }
});
test("arbitrary text is JSON data and cannot execute", () => {
  const s = spotify();
  s.track = '"; target.playpause(); //\n$(touch /tmp/never)';
  const f = fixture([s]);
  const selected = f.run("read").now;
  assert.equal(selected.track, s.track);
  assert.equal(f.run("control", JSON.stringify(selected), "evil();").error, "unavailable");
  assert.deepEqual(f.commands, []);
});
test("unknown or stopped playback never appears as playing", () => {
  const stopped = fixture([{ ...spotify(), state: "stopped" }]);
  assert.equal(stopped.run("read").now, null);
  const unknown = fixture([{ ...spotify(), state: "buffering" }]);
  assert.equal(unknown.run("read").error, "unavailable");
});

test("nonfinite, missing and nonpositive launch identity is refused", () => {
  for (const launch of [undefined, NaN, Infinity, 0, -1]) {
    const f = fixture([{ ...spotify(), launch }]);
    assert.equal(f.run("read").error, "unavailable");
    assert.deepEqual(f.calls, []);
  }
});

test("a selected player changing during native rediscovery rejects control", () => {
  for (const change of [
    (s) => {
      s.track = "track-b";
    },
    (s) => {
      s.state = "paused";
    },
  ]) {
    const s = spotify();
    const m = music();
    m.state = "paused";
    let armed = false;
    const f = fixture([s, m], (id) => {
      if (armed && id === "com.spotify.client") {
        armed = false;
        change(s);
      }
    });
    const selected = f.run("read").now;
    armed = true;
    assert.equal(f.run("control", JSON.stringify(selected), "play_pause").error, "changed");
    assert.deepEqual(f.commands, []);
  }
});

test("optional Spotify artwork remains bounded data and never changes control target", () => {
  const p = spotify();
  p.artwork = "https://i.scdn.co/image/" + "a".repeat(40);
  const f = fixture([p]);
  const selected = f.run("read").now;
  assert.equal(selected.artwork_url, p.artwork);
  assert.equal(f.run("control", JSON.stringify(selected), "play_pause").now, null);
  assert.deepEqual(f.commands, [[12, "play_pause"]]);
  p.artwork = "x".repeat(2000);
  assert.equal(f.run("read").now.artwork_url.length, 512);
});

const tv = () => ({ ...music(), app: "com.apple.TV", pid: 31 });
const vlc = () => ({
  ...spotify(),
  app: "org.videolan.vlc",
  pid: 32,
  source: "file:///Users/synthetic/Movie.mp4",
  duration: 120,
});
const quicktime = () => ({
  ...spotify(),
  app: "com.apple.QuickTimePlayerX",
  pid: 33,
  documents: [
    {
      title: "Movie",
      file: "file:///Users/synthetic/Movie.mov",
      modified: false,
      duration: 120,
      size: 2000,
      playing: true,
    },
  ],
});
test("public TV dictionary metadata and commands bind its own running PID", () => {
  const f = fixture([tv()]);
  const selected = f.run("read").now;
  assert.equal(selected.app, "com.apple.TV");
  assert.equal(selected.artist, "Artist");
  assert.equal(f.run("control", JSON.stringify(selected), "next").now, null);
  assert.deepEqual(f.commands, [[31, "next"]]);
});
test("VLC public player source is hashed and native next/previous are explicit", () => {
  const f = fixture([vlc()]);
  const selected = f.run("read").now;
  assert.equal(selected.app, "org.videolan.vlc");
  assert.match(selected.track, /^vlc:[a-f0-9]{64}$/);
  assert.ok(!JSON.stringify(selected).includes("/Users/"));
  assert.equal(f.run("control", JSON.stringify(selected), "previous").now, null);
  assert.deepEqual(f.commands, [[32, "previous"]]);
});
test("VLC refuses capture sources, DVD menus, invalid duration and path-like titles", () => {
  for (const change of [
    { source: "screen://" },
    { source: "avcapture://" },
    { menu: true },
    { duration: NaN },
    { title: "/Users/synthetic/private.mp4" },
  ]) {
    const f = fixture([{ ...vlc(), ...change }]);
    const result = f.run("read");
    assert.ok(result.now == null);
    assert.deepEqual(f.commands, []);
  }
});
test("QuickTime controls only an unmodified file-backed movie and never a recording command", () => {
  const f = fixture([quicktime()]);
  const selected = f.run("read").now;
  assert.match(selected.track, /^quicktime:[a-f0-9]{64}$/);
  assert.ok(!JSON.stringify(selected).includes("/Users/"));
  assert.equal(f.run("control", JSON.stringify(selected), "play_pause").now, null);
  assert.deepEqual(f.commands, [[33, "play_pause"]]);
  const paused = f.run("read", JSON.stringify(selected)).now;
  assert.equal(paused.playing, false);
  assert.equal(f.run("control", JSON.stringify(paused), "next").error, "unavailable");
  assert.equal(f.run("control", JSON.stringify(paused), "play_pause").now, null);
  assert.deepEqual(f.commands, [
    [33, "play_pause"],
    [33, "play_pause"],
  ]);
});
test("QuickTime live, modified, nonmovie and ambiguous documents cannot become controls", () => {
  for (const change of [
    { file: null },
    { modified: true },
    { duration: 0 },
    { size: 0 },
    { playing: false },
    { file: "screen://" },
    { file: "file:///dev/video.mov" },
    { file: "https://example.com/recording.mov" },
  ]) {
    const p = quicktime();
    Object.assign(p.documents[0], change);
    const f = fixture([p]);
    assert.ok(f.run("read").now == null);
    assert.deepEqual(f.commands, []);
  }
  const p = quicktime();
  p.documents.push({ ...p.documents[0], file: "file:///Users/synthetic/Other.mov" });
  assert.equal(fixture([p]).run("read").error, "ambiguous");
});
test("new native sources changing after selection reject stale commands", () => {
  const p = vlc();
  const f = fixture([p]);
  const selected = f.run("read").now;
  assert.equal(selected.app, "org.videolan.vlc");
  p.source = "file:///Users/synthetic/Different.mp4";
  assert.equal(f.run("control", JSON.stringify(selected), "play_pause").error, "changed");
  assert.deepEqual(f.commands, []);
});

test("native media source hashes match standard SHA256 including Unicode", () => {
  const { createHash } = require("node:crypto");
  const context = { ObjC: { import() {} } };
  vm.createContext(context);
  vm.runInContext(script, context);
  for (const value of ["", "abc", "/Users/synthetic/é😀 Movie.mov", "x".repeat(2000)])
    assert.equal(context.mediaHash(value), createHash("sha256").update(value).digest("hex"));
});

test("local media filenames with spaces remain private hashed identities", () => {
  const p = vlc();
  p.source = "/Users/synthetic/My Movies/é.mp4";
  const selected = fixture([p]).run("read").now;
  assert.match(selected.track, /^vlc:[a-f0-9]{64}$/);
  assert.ok(!JSON.stringify(selected).includes("My Movies"));
});

test("QuickTime cached movie approval is scoped to exact PID launch and source", () => {
  const p = quicktime(),
    f = fixture([p]);
  const selected = f.run("read").now;
  p.documents[0].playing = false;
  for (const change of [
    { pid: 99 },
    { launch: "99" },
    { track: "quicktime:" + "0".repeat(64) },
    { app: "org.videolan.vlc" },
  ])
    assert.equal(f.run("read", JSON.stringify({ ...selected, ...change })).now, null);
  assert.equal(f.run("read", JSON.stringify(selected)).now.playing, false);
  assert.deepEqual(f.commands, []);
});
test("QuickTime denial and timeout remain truthful failures", () => {
  for (const code of [-1743, -1744, -1712]) {
    const p = quicktime(),
      f = fixture([p]);
    p.documents[0].title = {
      toString() {
        throw { errorNumber: code };
      },
    };
    const result = f.run("read");
    assert.equal(result.error, code === -1712 ? "timeout" : "denied");
    assert.deepEqual(f.commands, []);
  }
});

test("scoped reads isolate a denied unrelated native player", () => {
  const f = fixture([spotify(), { ...music(), error: -1743 }]);
  assert.equal(f.run("read", "com.spotify.client").now.app, "com.spotify.client");
  assert.deepEqual(f.calls, [12]);
  assert.equal(f.run("read", "com.apple.Music").error, "denied");
});

test("scoped controls revalidate only the selected exact native player", () => {
  const s = spotify();
  const f = fixture([s, { ...music(), error: -1712 }]);
  const selected = f.run("read", "com.spotify.client").now;
  assert.equal(f.run("control", JSON.stringify(selected), "next").now, null);
  assert.deepEqual(f.commands, [[12, "next"]]);
  assert.ok(f.calls.every((pid) => pid === 12));
  s.track = "replacement";
  assert.equal(f.run("control", JSON.stringify(selected), "next").error, "changed");
  assert.deepEqual(f.commands, [[12, "next"]]);
});

test("scoped provider operations reject unknown identities before AppleEvents", () => {
  const f = fixture([spotify()]);
  for (const id of ["org.example.player", "com.spotify.client.evil", ""]) {
    assert.equal(f.run("read", id).error, "unavailable");
    assert.equal(f.run("control", JSON.stringify({ app: id }), "next").error, "unavailable");
  }
  assert.deepEqual(f.calls, []);
  assert.deepEqual(f.commands, []);
});

test("uncertain native mutation reports failure after exactly one dispatch", () => {
  for (const code of [-1743, -1712]) {
    const s = spotify();
    const f = fixture([s, { ...music(), error: -1743 }]);
    const selected = f.run("read", "com.spotify.client").now;
    s.commandError = code;
    assert.equal(
      f.run("control", JSON.stringify(selected), "next").error,
      code === -1712 ? "timeout" : "denied",
    );
    assert.deepEqual(f.commands, [[12, "next"]]);
    assert.ok(f.calls.every((pid) => pid === 12));
  }
});

const cog = () => ({
  ...spotify(),
  app: "org.cogx.cog",
  pid: 34,
  source: "file:///Users/synthetic/Album/Song.flac",
  duration: 180,
});
test("Cog public currentEntry is a private identity with explicit playback and skip commands", () => {
  for (const state of ["playing", "paused"]) {
    for (const action of ["play_pause", "next", "previous"]) {
      const f = fixture([{ ...cog(), state }]);
      const selected = f.run("read").now;
      assert.ok(selected, "Cog must be selected through its public dictionary");
      assert.match(selected.track, /^cog:[a-f0-9]{64}$/);
      assert.equal(selected.playing, state === "playing");
      assert.equal(selected.artist, "Artist");
      assert.ok(!JSON.stringify(selected).includes("/Users/"));
      assert.equal(f.run("control", JSON.stringify(selected), action).now, null);
      assert.deepEqual(f.commands, [
        [34, action === "play_pause" && state === "playing" ? "pause" : action],
      ]);
    }
  }
});
test("Cog refuses unknown playback and unsafe or incomplete sources", () => {
  for (const change of [
    { state: "buffering" },
    { state: "stopped" },
    { duration: -1 },
    { duration: Infinity },
    { source: "screen://" },
    { source: "file:///Users/synthetic/../private.flac" },
    { title: undefined },
    { title: null },
    { title: "/Users/synthetic/private.flac" },
    { artist: "https://example.com/private" },
  ]) {
    const f = fixture([{ ...cog(), ...change }]);
    assert.ok(f.run("read").now == null);
    assert.deepEqual(f.commands, []);
  }
});
test("Cog revalidates source state and process before controls and isolates denied providers", () => {
  for (const change of [
    { source: "file:///Users/synthetic/Other.flac" },
    { state: "paused" },
    { pid: 99 },
    { launch: "999" },
  ]) {
    const p = cog(),
      f = fixture([p, { ...music(), error: -1743 }]);
    const selected = f.run("read").now;
    assert.ok(selected);
    Object.assign(p, change);
    assert.equal(f.run("control", JSON.stringify(selected), "next").error, "changed");
    assert.deepEqual(f.commands, []);
    assert.ok(f.calls.every((pid) => pid === 34 || pid === 99));
  }
});
test("Cog public property errors and uncertain mutations never retry", () => {
  for (const code of [-1743, -1712]) {
    const p = cog(),
      f = fixture([p]);
    p.entryError = code;
    assert.equal(f.run("read").error, code === -1712 ? "timeout" : "denied");
    delete p.entryError;
    const selected = f.run("read").now;
    assert.ok(selected);
    p.commandError = code;
    assert.equal(
      f.run("control", JSON.stringify(selected), "next").error,
      code === -1712 ? "timeout" : "denied",
    );
    assert.deepEqual(f.commands, [[34, "next"]]);
  }
});

test("Cog permits missing artist metadata without exposing path-shaped labels", () => {
  for (const artist of ["", undefined, null]) {
    const f = fixture([{ ...cog(), artist }]);
    const selected = f.run("read").now;
    assert.ok(selected);
    assert.equal(selected.artist, "");
  }
});

test("Cog loaded audio entries support tracker formats and duration-unknown live streams", () => {
  for (const source of [
    "file:///Users/synthetic/Song.mod",
    "file:///Volumes/Music/Track.vgm",
    "https://radio.example/live",
  ]) {
    const f = fixture([{ ...cog(), source, duration: 0 }]);
    const selected = f.run("read").now;
    assert.ok(selected);
    assert.match(selected.track, /^cog:[a-f0-9]{64}$/);
    assert.ok(!JSON.stringify(selected).includes(source));
  }
});

const swinsian = () => ({
  ...spotify(),
  app: "com.swinsian.Swinsian",
  source: "/Users/synthetic/Music/example.flac",
  duration: 123,
});
const vox = () => ({ ...swinsian(), app: "com.coppertino.Vox", state: 1 });
test("Swinsian and VOX use their inspected public read/control contracts without source output", () => {
  for (const player of [swinsian, vox]) {
    for (const paused of [false, true]) {
      for (const control of ["play_pause", "next", "previous"]) {
        const p = player();
        if (paused) p.state = p.app === "com.coppertino.Vox" ? 0 : "paused";
        const f = fixture([p]);
        const selected = f.run("read").now;
        assert.ok(selected);
        assert.equal(selected.playing, !paused);
        assert.match(selected.track, /^(swinsian|vox):[a-f0-9]{64}$/);
        assert.ok(!JSON.stringify(selected).includes(p.source));
        assert.ok(!JSON.stringify(selected).includes(p.track));
        assert.equal(f.run("control", JSON.stringify(selected), control).now, null);
        assert.deepEqual(f.commands, [[p.pid, control]]);
      }
    }
  }
});
test("new native players reject malformed state, source, required identity, duration and labels", () => {
  for (const player of [swinsian, vox]) {
    for (const change of [
      { state: "buffering" },
      { state: false },
      { state: null },
      { source: "" },
      { source: "http://example.test/song.flac" },
      { source: "https://user:password@example.test/song" },
      { source: "/Users/synthetic/../secret.flac" },
      { source: "file:///Users/synthetic/%00secret.flac" },
      { source: "file:///Users/synthetic/%ZZ.flac" },
      { source: "screen://capture" },
      { track: "" },
      { track: null },
      { track: 5 },
      { track: "x".repeat(513) },
      { track: "private\nidentity" },
      { duration: -1 },
      { duration: NaN },
      { duration: Infinity },
      { duration: null },
      { duration: "123" },
      { title: "" },
      { title: null },
      { title: "https://example.test/secret" },
      { title: "HTTPS://example.test/secret" },
      { title: "FILE:///Users/synthetic/secret.flac" },
      { title: "/Users/synthetic/secret.flac" },
      { artist: "/Volumes/private/artist" },
    ]) {
      const f = fixture([{ ...player(), ...change }]);
      assert.ok(!f.run("read").now, JSON.stringify(change));
      assert.deepEqual(f.commands, []);
    }
  }
  assert.equal(fixture([{ ...swinsian(), state: "stopped" }]).run("read").now, null);
  for (const state of ["playing", "paused", -1, 2, "1"])
    assert.equal(fixture([{ ...vox(), state }]).run("read").error, "unavailable");
});
test("native loaded audio allows missing artists and duration-unknown streams", () => {
  for (const player of [swinsian, vox]) {
    for (const artist of [null, undefined, ""]) {
      const p = { ...player(), source: "https://radio.example.test/live", duration: 0, artist };
      const selected = fixture([p]).run("read").now;
      assert.ok(selected);
      assert.equal(selected.artist, "");
      assert.ok(!JSON.stringify(selected).includes(p.source));
    }
  }
});
test("new native players revalidate process, track, metadata and playback before a single dispatch", () => {
  for (const player of [swinsian, vox]) {
    for (const change of [
      { source: "/Users/synthetic/Music/changed.flac" },
      { track: "changed" },
      { title: "Changed" },
      { artist: "Changed" },
      { duration: 124 },
      { pid: 99 },
      { launch: "101" },
      { state: player === vox ? 0 : "paused" },
    ]) {
      const p = player(),
        f = fixture([p]);
      const selected = f.run("read").now;
      Object.assign(p, change);
      assert.ok(f.run("control", JSON.stringify(selected), "next").error);
      assert.deepEqual(f.commands, []);
    }
    const p = player();
    let reads = 0,
      armed = false;
    const f = fixture([p], () => {
      if (armed && ++reads === 3) p.source = "/Users/synthetic/Music/late.flac";
    });
    const selected = f.run("read").now;
    armed = true;
    assert.equal(f.run("control", JSON.stringify(selected), "play_pause").error, "changed");
    assert.deepEqual(f.commands, []);
  }
});
test("new native player denial, timeout, missing properties and uncertain mutation do not retry", () => {
  for (const player of [swinsian, vox]) {
    for (const code of [-1743, -1712, -1]) {
      const p = player(),
        f = fixture([p]);
      const selected = f.run("read").now;
      p.commandError = code;
      assert.ok(f.run("control", JSON.stringify(selected), "next").error);
      assert.deepEqual(f.commands, [[p.pid, "next"]]);
      const unavailable = fixture([{ ...player(), error: code }]);
      assert.ok(unavailable.run("read").error);
      assert.deepEqual(unavailable.commands, []);
    }
    const p = player(),
      f = fixture([p]);
    const selected = f.run("read").now;
    assert.equal(f.run("control", JSON.stringify(selected), "open").error, "unavailable");
    assert.deepEqual(f.commands, []);
  }
  assert.ok(fixture([{ ...swinsian(), entryError: -1 }]).run("read").error);
});
test("fixed native JXA allowlist matches Rust provider dispatch", () => {
  const rust = readFileSync(require("node:path").join(__dirname, "media_read.rs"), "utf8");
  const ids = [
    ...rust.match(/const NATIVE_IDS:[\s\S]+?= \[([\s\S]*?)\];/)[1].matchAll(/"([^"]+)"/g),
  ].map((match) => match[1]);
  const jsIds = [...script.match(/var ids = \[([\s\S]*?)\];/)[1].matchAll(/"([^"]+)"/g)].map(
    (match) => match[1],
  );
  assert.deepEqual(jsIds, ids);
});
