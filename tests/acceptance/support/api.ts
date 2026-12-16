import { expect, type APIRequestContext } from '@playwright/test';

export async function consultar(
  request: APIRequestContext,
  url: string,
  status = 200,
  token?: string,
) {
  const response = await request.get(url, {
    maxRedirects: 0,
    headers: token ? { Authorization: 'Bearer ' + token } : {},
  });
  expect(response.status()).toBe(status);
  const tipo = status === 503 ? 'application/problem+json' : 'application/json';
  expect(response.headers()['content-type'].split(';')[0]).toBe(tipo);
  return response.json();
}

export async function version(request: APIRequestContext, url: string) {
  const body = await consultar(request, url + '/api/health');
  expect(body).toMatchObject({
    status: 'ok',
    version: expect.stringMatching(/^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/),
  });
  return body.version;
}
