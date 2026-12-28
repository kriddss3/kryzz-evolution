import { seats } from './count.js';

export function summary(raw, remaining, cents) {
  return String(seats(raw, remaining)) + ' seats';
}
