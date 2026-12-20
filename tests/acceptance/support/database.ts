import { Client } from 'pg';

export const port = Number(process.env.AES_PORT_55432 ?? 55432);
export const databaseUrl = (name: string) =>
  `postgres://finanzas:finanzas@127.0.0.1:${port}/${name}`;

export async function admin(sql: string, name = 'postgres') {
  const client = new Client({
    connectionString: databaseUrl(name),
    connectionTimeoutMillis: 1500,
  });
  try {
    await client.connect();
    await client.query(sql);
  } finally {
    await client.end();
  }
}

// Fault injection that does not know the schema: in one test's own database, every write of a row
// that carries `marca` (letters, digits and hyphens) fails. Returns the function that removes it.
export async function fallarEscrituras(name: string, marca: string) {
  await admin(
    `CREATE FUNCTION aes_fallar_escritura() RETURNS trigger LANGUAGE plpgsql AS $$
     BEGIN
       IF position(TG_ARGV[0] IN row_to_json(NEW)::text) > 0 THEN
         RAISE EXCEPTION 'fallo provocado por la prueba' USING ERRCODE = 'disk_full';
       END IF;
       RETURN NEW;
     END $$;
     DO $$ DECLARE t record; BEGIN
       FOR t IN SELECT schemaname, tablename FROM pg_tables
                WHERE schemaname NOT IN ('pg_catalog', 'information_schema') LOOP
         EXECUTE format(
           'CREATE TRIGGER aes_fallar BEFORE INSERT OR UPDATE ON %I.%I
            FOR EACH ROW EXECUTE FUNCTION aes_fallar_escritura(%L)',
           t.schemaname, t.tablename, '${marca}');
       END LOOP;
     END $$;`,
    name,
  );
  return () => admin('DROP FUNCTION aes_fallar_escritura() CASCADE', name);
}
