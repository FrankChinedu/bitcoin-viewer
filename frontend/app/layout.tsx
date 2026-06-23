import type { Metadata } from "next";
import { Geist_Mono } from "next/font/google";
import Link from "next/link";
import "./globals.css";

const mono = Geist_Mono({
  variable: "--font-mono",
  subsets: ["latin"],
});

export const metadata: Metadata = {
  title: "bit-learner — Bitcoin Node Dashboard",
  description: "Live data from your own Bitcoin full node",
};

export default function RootLayout({
  children,
}: Readonly<{ children: React.ReactNode }>) {
  return (
    <html lang="en" className={`${mono.variable} h-full`}>
      <body className="min-h-full bg-zinc-950 text-zinc-100 antialiased">
        <header className="sticky top-0 z-10 border-b border-zinc-800 bg-zinc-950/90 backdrop-blur">
          <div className="mx-auto flex max-w-6xl items-center gap-6 px-4 py-3">
            <Link
              href="/"
              className="flex items-center gap-2 font-mono text-sm font-bold text-orange-400"
            >
              {/* ₿ is the Bitcoin currency symbol */}
              <span className="text-lg">₿</span> bit-learner
            </Link>
            <nav className="flex gap-4 text-sm text-zinc-400">
              <Link href="/#network" className="hover:text-zinc-100">
                Network
              </Link>
              <Link href="/#blockchain" className="hover:text-zinc-100">
                Blockchain
              </Link>
              <Link href="/#utxo" className="hover:text-zinc-100">
                UTXOs
              </Link>
              <Link href="/#supply" className="hover:text-zinc-100">
                Supply
              </Link>
            </nav>
            <div className="ml-auto text-xs text-zinc-600 font-mono">
              mainnet
            </div>
          </div>
        </header>
        <main className="mx-auto max-w-6xl px-4 py-8">{children}</main>
        <footer className="mx-auto max-w-6xl px-4 py-6 text-center text-xs text-zinc-700 font-mono">
          Data from your local Bitcoin full node · No third parties
        </footer>
      </body>
    </html>
  );
}
