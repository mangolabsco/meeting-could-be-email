#!/usr/bin/env node
// Triggers the release workflow and opens the run page.
// Usage: pnpm release <version>   e.g. pnpm release 0.2.0
import { execSync } from "node:child_process";

const version = process.argv[2];
if (!version || !/^\d+\.\d+\.\d+(-[A-Za-z0-9.]+)?$/.test(version.replace(/^v/, ""))) {
  console.error("usage: pnpm release <version>   e.g. pnpm release 0.2.0");
  process.exit(1);
}
const clean = version.replace(/^v/, "");

const origin = execSync("git remote get-url origin", { encoding: "utf8" }).trim();
const repo = origin.replace(/^[^:]*:\/\/|^git@[^:]+:/, "").replace(/^github\.com[/:]/, "").replace(/\.git$/, "");

const dispatch = `gh workflow run release.yml --ref main -f version=${clean} --repo ${repo}`;
console.log(`> ${dispatch}`);
console.log(execSync(dispatch, { encoding: "utf8" }).trim());

execSync("sleep 5");
const runId = execSync(
  `gh run list --workflow=release.yml --repo ${repo} -L 1 --json databaseId --jq '.[0].databaseId'`,
  { encoding: "utf8" },
).trim();
const url = `https://github.com/${repo}/actions/run/${runId}`;
console.log(`run: ${url}`);
try { execSync(`open "${url}"`, { stdio: "ignore" }); } catch { /* non-macOS */ }
