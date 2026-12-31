// Vercel evaluates this file at build time. Keep authentication and cookies
// on a single origin without putting server credentials into the client build.
const origin = process.env.RAILWAY_ORIGIN
if (!origin || !origin.startsWith('https://') || new URL(origin).origin !== origin)
  throw Error('Set RAILWAY_ORIGIN to the HTTPS API origin without a trailing slash.')
export const config = {
  framework: 'vite',
  installCommand: 'npm ci --ignore-scripts',
  buildCommand: 'npm run build',
  outputDirectory: 'dist',
  rewrites: [{ source: '/api/:path*', destination: origin + '/api/:path*' }],
  headers: [
    {
      source: '/(.*)',
      headers: [
        { key: 'X-Content-Type-Options', value: 'nosniff' },
        { key: 'Referrer-Policy', value: 'no-referrer' },
        {
          key: 'Content-Security-Policy',
          value:
            "default-src 'self'; style-src 'self' 'unsafe-inline'; object-src 'none'; frame-ancestors 'none'; base-uri 'none'",
        },
      ],
    },
  ],
}
