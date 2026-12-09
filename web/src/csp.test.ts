import type { HtmlTagDescriptor, Plugin } from "vite";
import { expect, it } from "vitest";

import config from "../vite.config";

it("the built page's first tag in its head is its policy", async () => {
  const csp = config.plugins
    ?.flat()
    .find((plugin): plugin is Plugin => (plugin as Plugin)?.name === "csp");
  const transform = csp?.transformIndexHtml;
  expect(csp?.apply).toBe("build");
  if (typeof transform !== "object") throw new Error("no csp transform");
  const tags = (await Reflect.apply(transform.handler, undefined, [
    "<html><head></head></html>",
  ])) as HtmlTagDescriptor[];
  expect(tags).toEqual([
    expect.objectContaining({
      tag: "meta",
      attrs: expect.objectContaining({
        "http-equiv": "Content-Security-Policy",
      }),
      injectTo: "head-prepend",
    }),
  ]);
});
