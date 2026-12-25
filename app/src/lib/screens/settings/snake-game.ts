// The game behind About's version line (SHELL-44; Lumen's Snake.kt, its rules kept): a snake on a 16 by 16 grid with
// a wall all round and one piece of food at a time. It contacts nothing, keeps nothing and changes nothing in Lumen.
export type Way = 'up' | 'down' | 'left' | 'right';
const D: Record<Way, [number, number]> = { up: [0, -1], down: [0, 1], left: [-1, 0], right: [1, 0] };
const against = (a: Way, b: Way) => D[a][0] === -D[b][0] && D[a][1] === -D[b][1];
export type Cell = [number, number];

export class SnakeGame {
  body: Cell[] = [];
  food: Cell | null = null;
  score = 0;
  /** Ended: it met the wall or itself, or (`won`) it fills the whole grid. */
  over = false;
  won = false;
  private moved: Way = 'right';
  private next: Way = 'right';
  constructor(
    readonly columns = 16,
    readonly rows = 16,
    private random: () => number = Math.random,
  ) {
    this.again();
  }
  again() {
    const y = Math.floor(this.rows / 2),
      x = Math.floor(this.columns / 2);
    this.body = [[x, y], [x - 1, y], [x - 2, y]];
    this.moved = this.next = 'right';
    this.score = 0;
    this.over = this.won = false;
    this.place();
  }
  /** The next move's way. Straight back into itself is not a way: it keeps going as it was. */
  turn(to: Way) {
    if (!this.over && !against(to, this.moved)) this.next = to;
  }
  private has(c: Cell, list = this.body) {
    return list.some((b) => b[0] === c[0] && b[1] === c[1]);
  }
  private place() {
    const free: Cell[] = [];
    for (let y = 0; y < this.rows; y++) for (let x = 0; x < this.columns; x++) if (!this.has([x, y])) free.push([x, y]);
    this.food = free.length ? free[Math.floor(this.random() * free.length)] : null;
    if (!this.food) this.over = this.won = true;
  }
  /** One move. False once it is over. */
  step(): boolean {
    if (this.over) return false;
    const [hx, hy] = this.body[0];
    const to: Cell = [hx + D[this.next][0], hy + D[this.next][1]];
    this.moved = this.next;
    const eats = !!this.food && to[0] === this.food[0] && to[1] === this.food[1];
    // The tail's cell is free again by the time the head gets there, unless it grows.
    const rest = eats ? this.body : this.body.slice(0, -1);
    if (to[0] < 0 || to[0] >= this.columns || to[1] < 0 || to[1] >= this.rows || this.has(to, rest)) {
      this.over = true;
      return false;
    }
    this.body = [to, ...rest];
    if (eats) {
      this.score++;
      this.place();
    }
    return !this.over;
  }
  /** How long a move takes, in milliseconds: quicker as it grows, never quicker than a person can follow. */
  get pace() {
    return Math.max(75, 170 - this.score * 5);
  }
}

/** Seven quick presses open the game: a press more than 1.5 s after the last starts the count again. */
export function presses(seven = 7, gap = 1500) {
  let n = 0,
    last = -Infinity;
  return (now: number) => {
    if (now - last > gap) n = 0;
    last = now;
    n++;
    if (n >= seven) {
      n = 0;
      return true;
    }
    return false;
  };
}
