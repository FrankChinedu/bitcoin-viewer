import type { NextConfig } from "next";

const nextConfig: NextConfig = {
  // Allow the Next.js HMR websocket to connect from any local network IP.
  // Without this, accessing the dev server from 192.168.x.x blocks hot reload.
  allowedDevOrigins: ["192.168.1.23"],
};

export default nextConfig;
