// The inline way: the engine travels inside the script. Load it before the first chart.
import { initInline } from "@oviyan/chart/inline";
import { drawCharts } from "./charts.js";

initInline().then(drawCharts);
