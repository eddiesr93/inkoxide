export const total = (amounts: number[]) => `$${amounts.reduce((sum, n) => sum + n, 0).toFixed(2)}`;
