import { expect, test } from "./fixtures";

/** Exercise WebKit's real audio engine without opening a physical microphone. */
test("the shipped audio worklet encodes a synthetic signal and stops cleanly", async ({ page }) => {
  const violations: string[] = [];
  page.on("console", (message) => {
    if (/Content.Security.Policy|Refused to/i.test(message.text())) violations.push(message.text());
  });
  await page.goto("/notebook");
  await expect(page.getByTestId("notebook-canvas")).toBeVisible();

  await page.evaluate(() => {
    const button = document.createElement("button");
    button.textContent = "Run synthetic audio check";
    document.body.append(button);
    button.onclick = async () => {
      const context = new AudioContext();
      const resume = context.resume();
      try {
        await context.audioWorklet.addModule("/worklets/pcm-recorder.js");
        await resume;
        const oscillator = context.createOscillator();
        oscillator.frequency.value = 440;
        const recorder = new AudioWorkletNode(context, "pcm-recorder");
        const silent = context.createGain();
        silent.gain.value = 0;
        const chunks: { bytes: number; level: number; nonzero: boolean }[] = [];
        recorder.port.onmessage = (event: MessageEvent<{ pcm: ArrayBuffer; level: number }>) => {
          chunks.push({
            bytes: event.data.pcm.byteLength,
            level: event.data.level,
            nonzero: new Int16Array(event.data.pcm).some((value) => value !== 0),
          });
          if (chunks.length === 3) button.textContent = JSON.stringify(chunks);
        };
        oscillator.connect(recorder).connect(silent).connect(context.destination);
        oscillator.start();

        button.addEventListener(
          "click",
          async () => {
            oscillator.stop();
            oscillator.disconnect();
            recorder.port.onmessage = null;
            recorder.disconnect();
            silent.disconnect();
            await context.close();
            const count = chunks.length;
            window.setTimeout(() => {
              button.textContent =
                context.state === "closed" && chunks.length === count
                  ? "Synthetic audio stopped"
                  : "Synthetic audio did not stop";
            }, 150);
          },
          { once: true },
        );
        button.onclick = null;
      } catch {
        await context.close();
        button.textContent = "Synthetic audio failed";
      }
    };
  });

  const button = page.getByRole("button", { name: "Run synthetic audio check" });
  await button.click();
  const result = page.getByRole("button", { name: /^\[/ });
  await expect(result).toBeVisible();
  const chunks = JSON.parse((await result.textContent()) ?? "[]") as {
    bytes: number;
    level: number;
    nonzero: boolean;
  }[];
  expect(chunks).toHaveLength(3);
  for (const chunk of chunks) {
    expect(chunk.bytes).toBe(3200);
    expect(chunk.level).toBeGreaterThan(0);
    expect(chunk.level).toBeLessThanOrEqual(1);
    expect(chunk.nonzero).toBe(true);
  }
  await result.click();
  await expect(
    page.getByRole("button", { name: "Synthetic audio stopped", exact: true }),
  ).toBeVisible();
  expect(violations).toEqual([]);
});
