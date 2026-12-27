export interface Lamp {
  id: string;
  label: string;
}

export function describeLamp(item: Lamp): string {
  return `${item.id} ${item.label}`;
}

export const lampPort = 7717; // the port of the lamp itself
