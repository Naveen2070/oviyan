// Sample data shared by the two demo pages.
export const months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

export const randomValues = (): number[] => months.map(() => 10 + Math.round(Math.random() * 90));
