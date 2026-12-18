import { describe, expect, it } from "vitest";
import { renderWriteInput, ScreenWriteRequest } from "./screen-write";

const source = {
  transcript: "write a paragraph about cells",
  app: "markedit.exe",
  scope: "window",
  context: "source_only",
} as const;

describe("source-only writing authority", () => {
  it("requires an explicit source-only context before accepting an absent image", () => {
    expect(ScreenWriteRequest.safeParse(source).success).toBe(true);
    expect(ScreenWriteRequest.safeParse({ ...source, context: undefined }).success).toBe(false);
    expect(ScreenWriteRequest.safeParse({ ...source, scope: "monitor" }).success).toBe(false);
  });
  it("does not let a source-only request attach screen pixels or gathered material", () => {
    const image = { jpeg: "/9j/AA==", width: 800, height: 600 };
    expect(ScreenWriteRequest.safeParse({ ...source, image }).success).toBe(false);
    expect(ScreenWriteRequest.safeParse({ ...source, material: "existing source" }).success).toBe(
      false,
    );
    expect(ScreenWriteRequest.safeParse({ ...source, selection: "existing source" }).success).toBe(
      false,
    );
    expect(ScreenWriteRequest.safeParse({ ...source, context: undefined, image }).success).toBe(
      true,
    );
  });
  it("tells the model that existing document content is unavailable", () => {
    const input: unknown = JSON.parse(renderWriteInput(ScreenWriteRequest.parse(source)));
    expect(input).toHaveProperty(
      "screenshot",
      "not supplied; existing document content is unavailable",
    );
    expect(input).not.toHaveProperty("material");
    expect(input).not.toHaveProperty("image");
  });
});

describe("explicit selected-source rewriting", () => {
  const selected = { ...source, context: "selected_source", selection: "One selected sentence." };

  it("accepts only the bounded excerpt from a supported editor without pixel or file metadata", () => {
    const body = ScreenWriteRequest.parse(selected);
    const model: unknown = JSON.parse(renderWriteInput(body));
    expect(model).toHaveProperty("selection", selected.selection);
    expect(model).not.toHaveProperty("screenshot");
    for (const attachment of [
      { image: { jpeg: "/9j/AA==", width: 800, height: 600 } },
      { material: "another document" },
      { path: "/Users/student/private.md" },
      { revision: "opaque" },
      { scope: "monitor" },
      { app: "winword.exe" },
      { app: null },
      { selection: undefined },
      { selection: " \t" },
      { selection: "a".repeat(2001) },
      { selection: "abc\u0000def" },
      { selection: "abc\u202edef" },
    ]) {
      expect(ScreenWriteRequest.safeParse({ ...selected, ...attachment }).success).toBe(false);
    }
  });
});
