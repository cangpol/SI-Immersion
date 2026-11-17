import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { HalamanKesehatan } from "./HalamanKesehatan";

function tampil() {
  render(
    <QueryClientProvider client={new QueryClient()}>
      <HalamanKesehatan />
    </QueryClientProvider>,
  );
}

afterEach(() => vi.unstubAllGlobals());

describe("HalamanKesehatan", () => {
  it("menampilkan 'sehat' saat backend menjawab", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => Response.json({ status: "sehat" })),
    );
    tampil();
    expect(await screen.findByText(/Backend sehat/)).toBeInTheDocument();
  });

  it("menampilkan cara memperbaiki saat backend mati", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => {
        throw new TypeError("gagal");
      }),
    );
    tampil();
    expect(await screen.findByText(/tidak terjangkau/)).toBeInTheDocument();
    expect(screen.getByText(/cargo run/)).toBeInTheDocument();
  });
});
