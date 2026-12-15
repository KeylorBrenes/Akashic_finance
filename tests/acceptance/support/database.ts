import { Client } from 'pg';

export const port = Number(process.env.AES_PORT_55432 ?? 55432);
export const databaseUrl = (name: string) =>
  `postgres://finanzas:finanzas@127.0.0.1:${port}/${name}`;

export async function admin(sql: string) {
  const client = new Client({
    connectionString: databaseUrl('postgres'),
    connectionTimeoutMillis: 1500,
  });
  try {
    await client.connect();
    await client.query(sql);
  } finally {
    await client.end();
  }
}
