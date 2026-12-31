import CodeMirror from '@uiw/react-codemirror'
import { javascript } from '@codemirror/lang-javascript'
import { EditorView, Decoration } from '@codemirror/view'
import { HighlightStyle, syntaxHighlighting } from '@codemirror/language'
import { tags } from '@lezer/highlight'
import { useMemo } from 'react'
import { Copy, Check, Minus, Plus } from 'lucide-react'
import { useState } from 'react'
const ts = javascript({ typescript: true })
const shade = syntaxHighlighting(
  HighlightStyle.define([
    { tag: tags.keyword, color: '#53518a' },
    { tag: tags.typeName, color: '#156858' },
    { tag: tags.number, color: '#81512c' },
    { tag: tags.string, color: '#0c7460' },
    { tag: tags.function(tags.variableName), color: '#42546e' },
    { tag: tags.comment, color: '#626b68' },
  ]),
)
const focus = EditorView.theme({ '&.cm-focused': { outline: 'none' } })
export function Editor({
  value,
  onChange,
  other,
  after = false,
}: {
  value: string
  onChange?: (s: string) => void
  other: string
  after?: boolean
}) {
  const [copied, copy] = useState(false)
  const [copyFailed, reportFailure] = useState(false)
  const extensions = useMemo(
    () => [
      ts,
      shade,
      focus,
      // CodeMirror puts the editable textbox inside the React wrapper.
      // Name the focusable node so keyboard users can distinguish the two revisions.
      EditorView.contentAttributes.of({ 'aria-label': after ? 'After function' : 'Before function' }),
      EditorView.lineWrapping,
      EditorView.decorations.compute(['doc'], (state) => {
        const lines = other.split('\n')
        const ids = []
        for (let i = 1; i <= state.doc.lines; i++) {
          const row = state.doc.line(i)
          if (row.text.trim() && row.text !== lines[i - 1])
            ids.push(Decoration.line({ class: after ? 'added' : 'removed' }).range(row.from))
        }
        return Decoration.set(ids)
      }),
    ],
    [other, after],
  )
  return (
    <section className="editor">
      <div className="editorTop">
        <span className={after ? 'side plus' : 'side minus'}>
          {after ? <Plus size={14} /> : <Minus size={14} />}
        </span>
        <b>{after ? 'After' : 'Before'}</b>
        <span className="grow" />
        <span className="language">TypeScript</span>
        <button
          type="button"
          className="icon"
          title="Copy code"
          aria-label={'Copy ' + (after ? 'after' : 'before')}
          onClick={async () => {
            try {
              await navigator.clipboard.writeText(value)
              reportFailure(false)
              copy(true)
              setTimeout(() => copy(false), 1400)
            } catch {
              reportFailure(true)
            }
          }}
        >
          {copied ? <Check /> : <Copy />}
        </button>
      </div>
      {copyFailed && (
        <p role="alert" className="error">
          Clipboard unavailable. Select the code and copy it manually.
        </p>
      )}
      <CodeMirror
        value={value}
        onChange={onChange}
        editable={!!onChange}
        height="206px"
        extensions={extensions}
        basicSetup={{
          foldGutter: false,
          highlightActiveLine: false,
          highlightActiveLineGutter: false,
          autocompletion: false,
          searchKeymap: true,
        }}
      />
    </section>
  )
}
