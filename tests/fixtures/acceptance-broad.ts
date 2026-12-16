// named TS comment 😀
import { readFile as read } from "node:fs";
interface Box<T extends string> { value: T; map<U>(f: (v: T) => U): Box<U>; }
class Store<T> implements Box<T> {
  value: T;
  constructor(value: T) { this.value = value; }
  map<U>(f: (v: T) => U): Box<U> { for (let i = 0; i < 2; i++) { if (i === 1) return new Store(f(this.value)); } return this as unknown as Box<U>; }
}
const records = [{"same": "literal"}, {"same": "literal"}, {[read.name]: "computed"}];
