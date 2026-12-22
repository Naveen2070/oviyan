// What a connected Android phone says about itself, for the benchmark records. Needs adb, not root.
import { execFileSync } from "node:child_process";

const sh = (command) => execFileSync("adb", ["shell", command]).toString().trim();

export function phoneSpec() {
  const prop = (name) => sh(`getprop ${name}`);
  // one line per core, in kHz; some phones may not allow reading it
  const speeds = sh("cat /sys/devices/system/cpu/cpu[0-9]*/cpufreq/cpuinfo_max_freq 2>/dev/null || true").split(/\s+/).filter(Boolean);
  const clusters = new Map();
  for (const khz of speeds.map(Number).sort((a, b) => b - a)) {
    const ghz = `${(khz / 1e6).toFixed(1)} GHz`;
    clusters.set(ghz, (clusters.get(ghz) ?? 0) + 1);
  }
  const kib = Number(/MemTotal:\s+(\d+)/.exec(sh("cat /proc/meminfo"))?.[1]);
  return {
    Device: `${prop("ro.product.manufacturer")} ${prop("ro.product.model")}`,
    SoC: `${prop("ro.soc.manufacturer")} ${prop("ro.soc.model")}`.trim() || prop("ro.board.platform"),
    CPU: speeds.length ? `${speeds.length} cores: ${[...clusters].map(([ghz, n]) => `${n}x ${ghz}`).join(", ")}` : "unknown",
    RAM: kib ? `${(kib / 2 ** 20).toFixed(1)} GB usable` : "unknown",
    Screen: sh("wm size").replace(/^Physical size: /, "").split("\n")[0],
    OS: `Android ${prop("ro.build.version.release")}`,
  };
}
