import assert from "node:assert/strict";
import { test } from "node:test";
import { inRange } from "../src/dates.ts";
import { matches, parseSearch } from "../src/search.ts";

const video = { title: "First weld: a tutorial", channel: "Kiwi Workshop", category: "Learning", tag: "Tutorial\nMetal" };
const all = Object.values(video).join("\n");
const hit = (q: string) => matches(parseSearch(q), video, all);

test("search fields", () => {
  for (const q of ["", "weld", "kiwi weld", "title: weld", "title:weld", "title: weld, category: learning", "title:weld channel:kiwi", "creator: kiwi", "title: tutorial first",
    'title:"first weld"', "tag: metal", "TITLE: WELD", "title:weld, kiwi", "title: weld,", "weld - tutorial", "title："+"weld", "ｗｅｌｄ", '"first wel']) assert.ok(hit(q), q);
  for (const q of ["lathe", "title: kiwi", "channel: weld", "title: weld, category: music", 'title:"weld first"', "title: weld lathe"]) assert.ok(!hit(q), q);
});
test("search exclusions", () => {
  for (const q of ["-lathe", "-title: kiwi", "weld -lathe", "title: weld -lathe", '-"weld first"', "-tag: music, weld"]) assert.ok(hit(q), q);
  for (const q of ["-weld", "-title: weld", "kiwi -tutorial", "title: first -weld", '-"first weld"', "kiwi, -tag: metal"]) assert.ok(!hit(q), q);
});
test("ordinary punctuation is searchable", () => {
  const f = (t: string, q: string) => matches(parseSearch(q), { title: t }, t);
  assert.ok(f("Re:Zero episode 1", "re:zero"));
  assert.ok(f("【ASMR】耳マッサージ", "耳マッサージ"));
  assert.ok(f("anything", "tag: x"), "fields a screen lacks are ignored");
});

test("dates", () => {
  const now = Date.UTC(2026, 11, 30);
  const at = (upload_date: string, approx_date = false) => ({ upload_date, approx_date }) as any;
  assert.equal(inRange(at("20240101"), "", "2024-01-01", now), "yes");
  assert.equal(inRange(at("20240102"), "", "2024-01-01", now), "no");
  assert.equal(inRange(at("20240101"), "2024-01-01", "2024-01-01", now), "yes");
  assert.equal(inRange(at(""), "", "2024-01-01", now), "none");
  // "3 years ago" on 30 Dec 2026 is somewhere in 2023 or the last days of 2022.
  const three = at("20231230", true);
  assert.equal(inRange(three, "", "2024-01-01", now), "yes");
  assert.equal(inRange(three, "", "2023-06-01", now), "unsure");
  assert.equal(inRange(three, "", "2022-06-01", now), "no");
  assert.equal(inRange(three, "2023-06-01", "", now), "unsure");
  assert.equal(inRange(three, "2022-01-01", "", now), "yes");
  assert.equal(inRange(three, "2024-06-01", "", now), "no");
});
