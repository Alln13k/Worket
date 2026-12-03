import { describe, expect, it } from "vitest";
import { remoteWebUrl } from "./GitPanel";

describe("remoteWebUrl", () => {
  it("turns an ssh remote into its web page", () => {
    expect(remoteWebUrl("git@github.com:alln13k/worket.git")).toBe(
      "https://github.com/alln13k/worket",
    );
  });
  it("drops the .git suffix of https remotes", () => {
    expect(remoteWebUrl("https://gitlab.com/a/b.git")).toBe(
      "https://gitlab.com/a/b",
    );
  });
  it("gives nothing for local paths", () => {
    expect(remoteWebUrl("/srv/repos/b.git")).toBeNull();
  });
});
