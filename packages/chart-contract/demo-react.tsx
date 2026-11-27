// `pnpm demo:react`: the React component, to look at by eye.
import { Chart, type Series } from "@oviyan/react";
import { StrictMode, useMemo, useState } from "react";
import { createRoot } from "react-dom/client";
import { months, randomValues } from "./demo-data.ts";

const xAxis = { categories: months }; // a constant, so it is never copied again

function Demo() {
  const [values, setValues] = useState(randomValues);
  // memoised: a new series object copies the data into the engine again
  const line = useMemo<Series[]>(() => [{ type: "line", y: values }], [values]);
  const bar = useMemo<Series[]>(() => [{ type: "bar", y: values, color: "#2F855A" }], [values]);

  return (
    <main>
      <h1>Oviyan React demo</h1>
      <button onClick={() => setValues(randomValues())}>Change data</button>
      <h2>Line, with width and height props</h2>
      <Chart series={line} width={600} height={260} />
      <h2>Bar, sized by CSS</h2>
      <Chart series={bar} xAxis={xAxis} className="sized" />
      <h2>No height anywhere: 300px, with a console warning</h2>
      <Chart series={line} />
    </main>
  );
}

createRoot(document.getElementById("app")!).render(
  <StrictMode>
    <Demo />
  </StrictMode>,
);
