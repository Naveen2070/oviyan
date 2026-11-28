// A server component: the chart marks itself "use client", so a page needs no wrapper of its own.
import { Chart } from "@oviyan/react";

const y = [1, 3, 2, 5];

export default function Page() {
  return (
    <>
      <Chart series={[{ type: "line", y, color: "#ff0000" }]} width={400} height={200} />
      <Chart
        series={[{ type: "bar", y, color: "#0000ff" }]}
        xAxis={{ categories: ["a", "b", "c", "d"] }}
        width={400}
        height={200}
      />
    </>
  );
}
