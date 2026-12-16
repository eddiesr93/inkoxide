import { withInkoxideTailwind } from '@inkoxide/tailwind/plugin';
import type { NextConfig } from 'next';

const nextConfig: NextConfig = {
  serverExternalPackages: ['inkoxide', '@inkoxide/react', '@inkoxide/tailwind'],
};

export default withInkoxideTailwind(nextConfig);
