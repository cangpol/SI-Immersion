import type { components } from "../../api/schema";

type Saya = components["schemas"]["Saya"];
type Peran = components["schemas"]["Peran"];

/** Apakah pengguna memegang salah satu peran. Hanya petunjuk tampilan: server tetap memeriksa peran dan cakupan. */
export function punyaPeran(saya: Pick<Saya, "peran"> | null | undefined, ...peran: Peran[]): boolean {
  return !!saya?.peran.some((p) => peran.includes(p.peran));
}
