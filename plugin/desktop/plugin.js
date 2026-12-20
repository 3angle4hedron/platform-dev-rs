// Phone — native Lobotomy Labs Desktop plugin.
// Plain ESM, no build step. Backend: plugin_api.py routes under /api/plugins/phone via ctx.rest.
// Registers a main page (/phone), a sidebar row labelled "Phone", and a palette command.
import { ROUTES_AREA, SIDEBAR_NAV_AREA, PALETTE_AREA, host } from '@lobotomy/plugin-sdk'
import { useState, useEffect, useCallback } from 'react'
import { jsx, jsxs } from 'react/jsx-runtime'

const ID = 'phone'
let pluginCtx = null

const card = { background: 'var(--card, rgba(255,255,255,0.04))', border: '1px solid var(--border, rgba(255,255,255,0.12))', borderRadius: 10, padding: 14, marginBottom: 12 }
const row = { display: 'flex', gap: 10, alignItems: 'center', padding: '8px 10px', borderRadius: 8 }
const btn = { padding: '6px 12px', borderRadius: 7, border: '1px solid rgba(255,255,255,0.2)', background: '#6d4fd6', color: '#fff', cursor: 'pointer', fontSize: 13 }
const btnAlt = { padding: '6px 12px', borderRadius: 7, border: '1px solid rgba(255,255,255,0.2)', background: 'transparent', color: 'inherit', cursor: 'pointer', fontSize: 13 }
const mono = { fontFamily: 'ui-monospace, SFMono-Regular, Menlo, monospace', fontSize: 12 }
const input = { padding: '6px 8px', borderRadius: 7, border: '1px solid rgba(255,255,255,0.2)', background: 'transparent', color: 'inherit', fontSize: 13, minWidth: 150 }

function PhonePage() {
  const [devices, setDevices] = useState(null)
  const [status, setStatus] = useState(null)
  const [log, setLog] = useState('')
  const [busy, setBusy] = useState(false)
  const [addr, setAddr] = useState('')
  const [code, setCode] = useState('')
  const [conn, setConn] = useState('')

  const refresh = useCallback(() => {
    if (!pluginCtx) return
    pluginCtx.rest('status').then(s => {
      setStatus(s)
      setDevices({ devices: (s && s.devices) || [], default: s && s.default })
    }).catch(e => setLog(String((e && e.message) || e)))
  }, [])

  useEffect(() => { refresh() }, [refresh])

  function act(path, body, label) {
    if (!pluginCtx) return
    setBusy(true)
    setLog(label + '…')
    pluginCtx.rest(path, { method: 'POST', body: body || {} }).then(r => {
      if (path === 'launch' || path === 'mirror') {
        setLog(label + ' started' + (r && r.pid ? ' (pid ' + r.pid + ')' : ''))
      } else {
        setLog((r && (r.stdout || '') + (r.stderr || '')) || (label + ' done'))
      }
      refresh()
    }).catch(e => setLog(label + ' failed: ' + String((e && e.message) || e)))
      .then(() => setBusy(false))
  }

  const list = (devices && devices.devices) || []
  const def = devices && devices.default
  return jsxs('div', { style: { padding: 18, maxWidth: 1000, margin: '0 auto', color: 'inherit' }, children: [
    jsxs('div', { style: { display: 'flex', alignItems: 'center', gap: 12, marginBottom: 14 }, children: [
      jsx('h1', { style: { fontSize: 22, fontWeight: 600, margin: 0 }, children: 'Phone' }),
      jsx('span', { style: { opacity: 0.7, fontSize: 13 }, children: status && status.version ? status.version : 'platform-dev' }),
      jsx('span', { style: { flex: 1 } }),
      jsx('button', { style: btnAlt, onClick: refresh, disabled: busy, children: 'Refresh' })
    ] }),
    jsxs('div', { style: card, children: [
      jsx('div', { style: { fontWeight: 600, marginBottom: 8 }, children: 'Devices' }),
      list.length === 0 ? jsx('div', { style: { opacity: 0.7 }, children: 'No phones attached. Enable USB debugging or Wireless debugging on the phone.' }) : null,
      ...list.map(d => jsxs('div', { style: { ...row, background: d.serial === def ? 'rgba(109,79,214,0.16)' : 'transparent' }, children: [
        jsx('span', { style: { ...mono, flex: 1 }, children: d.serial }),
        jsx('span', { style: { ...mono, opacity: 0.7 }, children: d.model || '-' }),
        jsx('span', { style: { fontSize: 11, padding: '2px 7px', borderRadius: 999, background: d.state === 'device' ? '#1f3a2a' : '#4a1f24', color: d.state === 'device' ? '#86efac' : '#fca5a5' }, children: d.state }),
        d.serial === def ? jsx('span', { style: { fontSize: 11, opacity: 0.7 }, children: 'default' }) : null
      ] }, d.serial))
    ] }),
    jsxs('div', { style: card, children: [
      jsx('div', { style: { fontWeight: 600, marginBottom: 8 }, children: 'Actions' }),
      jsxs('div', { style: { display: 'flex', gap: 8, flexWrap: 'wrap' }, children: [
        jsx('button', { style: btn, disabled: busy, onClick: () => act('launch', { app: 'ai.lobotomy.mobile' }, 'Launch Lobotomy Labs Agent (Android)'), children: 'Launch Lobotomy Labs Agent (Android)' }),
        jsx('button', { style: btnAlt, disabled: busy, onClick: () => act('mirror', {}, 'Mirror phone'), children: 'Mirror phone' }),
        jsx('button', { style: btnAlt, disabled: busy, onClick: () => act('reverse', { port: 9120 }, 'Reverse tcp:9120'), children: 'Reverse gateway port' }),
        jsx('button', { style: btnAlt, disabled: busy, onClick: () => act('screenshot', {}, 'Screenshot'), children: 'Screenshot' }),
        jsx('button', { style: btnAlt, disabled: busy, onClick: () => act('logcat', { lines: 200 }, 'Logcat'), children: 'Logcat' })
      ] })
    ] }),
    jsxs('div', { style: card, children: [
      jsx('div', { style: { fontWeight: 600, marginBottom: 8 }, children: 'Wireless debugging' }),
      jsx('div', { style: { opacity: 0.7, fontSize: 12, marginBottom: 8 }, children: 'Android 11+: Developer options → Wireless debugging → Pair device with pairing code (pairing IP:port + 6-digit code), then the connect port from the Wireless debugging screen.' }),
      jsxs('div', { style: { display: 'flex', gap: 8, flexWrap: 'wrap', alignItems: 'center' }, children: [
        jsx('input', { style: input, placeholder: 'pair ip:port', value: addr, onChange: e => setAddr(e.target.value) }),
        jsx('input', { style: input, placeholder: '6-digit code', value: code, onChange: e => setCode(e.target.value) }),
        jsx('input', { style: input, placeholder: 'connect ip:port (optional)', value: conn, onChange: e => setConn(e.target.value) }),
        jsx('button', {
          style: btn,
          disabled: busy || !addr.trim() || !code.trim(),
          onClick: () => act('wireless-pair', { address: addr.trim(), code: code.trim(), connect: conn.trim() || undefined }, 'Wireless pair'),
          children: 'Pair + connect'
        })
      ] })
    ] }),
    jsxs('div', { style: card, children: [
      jsx('div', { style: { fontWeight: 600, marginBottom: 8 }, children: 'Output' }),
      jsx('pre', { style: { ...mono, whiteSpace: 'pre-wrap', maxHeight: 320, overflow: 'auto', margin: 0 }, children: log || '' })
    ] })
  ] })
}

export default {
  id: ID,
  name: 'Phone',
  defaultEnabled: true,
  register(ctx) {
    pluginCtx = ctx
    ctx.registerMany([
      { id: 'page', area: ROUTES_AREA, data: { path: '/phone' }, render: () => jsx(PhonePage, {}) },
      { id: 'nav', area: SIDEBAR_NAV_AREA, data: { path: '/phone', label: 'Phone', codicon: 'device-mobile', group: 'tools' } },
      { id: 'open', area: PALETTE_AREA, data: { id: 'phone.open', label: 'Open Phone', keywords: ['phone', 'android', 'scrcpy', 'mirror'], run: () => host.navigate('/phone') } }
    ])
    ctx.onDispose(() => { pluginCtx = null })
  }
}
