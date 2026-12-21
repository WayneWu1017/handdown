import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';
import assert from 'node:assert/strict';
import test from 'node:test';

const template = JSON.parse(readFileSync(new URL('./hosting.json', import.meta.url), 'utf8'));
const functionCode = template.Resources.EdgeRouting.Properties.FunctionCode;
const handler = runInNewContext(functionCode + '\nhandler');

function request(uri, host = 'handdown.dev', querystring = {}) {
  return handler({ request: { uri, headers: { host: { value: host } }, querystring } });
}

test('Astro directory routes resolve to their own index', () => {
  assert.equal(request('/').uri, '/index.html');
  assert.equal(request('/zh-tw/benchmarks/paired/').uri, '/zh-tw/benchmarks/paired/index.html');
  assert.equal(request('/_astro/example.css').uri, '/_astro/example.css');
  assert.equal(request('/404.html').uri, '/404.html');
});

test('redirect extensionless paths to the canonical directory URL', () => {
  const result = request('/benchmarks/paired', 'handdown.dev', { metric: { value: 'time' } });
  assert.equal(result.statusCode, 301);
  assert.equal(result.headers.location.value, 'https://handdown.dev/benchmarks/paired/?metric=time');
});

test('www redirects to the primary host with path and query intact', () => {
  const result = request('/zh-tw/start/', 'www.handdown.dev', { tag: { multiValue: [{ value: 'a' }, { value: 'b%20c' }] } });
  assert.equal(result.statusCode, 301);
  assert.equal(result.headers.location.value, 'https://handdown.dev/zh-tw/start/?tag=a&tag=b%20c');
});

test('CloudFront hostname remains available for deployment checks', () => {
  assert.equal(request('/benchmarks/', 'example.cloudfront.net').uri, '/benchmarks/index.html');
});

test('only the immutable GitHub production subject can assume the role', () => {
  const policy = template.Resources.DeployRole.Properties.AssumeRolePolicyDocument;
  assert.equal(policy.Statement.length, 1);
  assert.deepEqual(policy.Statement[0].Condition.StringEquals, {
    'token.actions.githubusercontent.com:aud': 'sts.amazonaws.com',
    'token.actions.githubusercontent.com:sub': 'repo:WayneWu1017@111260258/handdown@1477495020:environment:website-production',
  });
});
