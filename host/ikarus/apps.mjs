import {readFileSync} from 'node:fs';

// The Rust program reads the same table. This collector is a service, so it belongs to no app and asks the first one.
export const [orca] = JSON.parse(readFileSync(new URL('./apps.json', import.meta.url), 'utf8'));
