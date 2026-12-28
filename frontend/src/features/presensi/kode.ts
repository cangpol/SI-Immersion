/** `K7M2QP` ditampilkan `K7M 2QP` agar mudah dibaca dan diketik; server mengabaikan spasinya. */
export const tampilanKode = (kode: string) => `${kode.slice(0, 3)} ${kode.slice(3)}`;
