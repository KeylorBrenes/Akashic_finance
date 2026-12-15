import { defineConfig } from '@playwright/test';

export default defineConfig({
  fullyParallel: true,
  expect: { timeout: Number(process.env.AES_EXPECT_TIMEOUT ?? 5000) },
  globalSetup: './support/setup.ts',
});
