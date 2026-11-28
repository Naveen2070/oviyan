import { Chart, type Series, type XAxis } from "@oviyan/react";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

// constants, so a re-render does not copy the data again
const line: Series[] = [{ type: "line", y: [1, 3, 2, 5], color: "#ff0000" }];
const bar: Series[] = [{ type: "bar", y: [1, 3, 2, 5], color: "#0000ff" }];
const categories: XAxis = { categories: ["a", "b", "c", "d"] };

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <Chart series={line} width={400} height={200} />
    <Chart series={bar} xAxis={categories} width={400} height={200} />
  </StrictMode>,
);
