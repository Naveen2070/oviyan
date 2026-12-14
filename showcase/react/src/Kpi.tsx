interface KpiProps {
  label: string;
  value: string;
  unit?: string;
  hint?: string;
  /** Extra class on the value, such as `is-good` or `is-bad`. */
  tone?: string;
}

/** One card of the `.kpis` row. */
export function Kpi({ label, value, unit, hint, tone }: KpiProps) {
  return (
    <div className="kpi">
      <div className="kpi-label">{label}</div>
      <div className={tone ? `kpi-value ${tone}` : "kpi-value"}>
        {value}
        {unit && <span className="kpi-unit">{unit}</span>}
      </div>
      {hint && <div className="kpi-hint">{hint}</div>}
    </div>
  );
}
