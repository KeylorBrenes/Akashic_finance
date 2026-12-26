type Paso = (orden: string) => Promise<string>;

// After closing a form with something written: the discard question, if the client asks it, is
// answered with «Descartar». A client that does not ask has no such control and the click fails,
// which is ignored; either way the question is not left on screen.
export async function descartarSiPregunta(paso: Paso) {
  await paso('click descartar-cambios').catch(() => {});
  await paso('absent Descartar');
}
