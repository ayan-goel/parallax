import { savedObservation } from '../engine/agent/saved.ts'
import { eligibleQuestion } from '../engine/agent/eligible.ts'
import type { ReactNode } from 'react'
import { AgentReview, SavedCase } from './AgentReview.tsx'
import { Clarify } from './Clarify.tsx'
import { buildQuestion, askable } from '../engine/questions.ts'
import { DecisionCases } from './DecisionCases.tsx'
import { suggestion } from '../engine/trials.ts'
import { authorization } from '../engine/leads.ts'
import { useMemo } from 'react'
import { ArrowRight, BookOpen, ChevronRight, CornerDownLeft } from 'lucide-react'
import { answerQuestion, type businessView } from '../engine/briefs.ts'
import {
  inputLabel,
  readable,
  scope,
  type Catalog,
  type Behavior,
  type Example,
} from '../engine/catalog.ts'
import { commitments } from '../engine/commitments.ts'
import { display } from '../engine/types.ts'
import type { Space } from '../engine/review.ts'
import { Leads } from './Leads.tsx'
import { CaseRows } from './CaseRows.tsx'
import { Values } from './Expectation.tsx'
import { Commitments } from './Commitments.tsx'
import { Proof, unsupportedCount } from './Evidence.tsx'

export const badge = (tier: string) =>
  'badge ' + (tier === 'Not checked' ? 'warn' : tier === 'Tested' ? 'neutral' : '')
export type Draft = { item: Behavior; field?: string; start?: Example; trial?: Example }

export function Questions({
  assistant,
  map,
  guide,
  space,
  id,
  question,
  type,
  submitted,
  answer,
  show,
  create,
  busy,
  inspect,
}: {
  assistant: boolean
  map: Catalog
  guide: ReturnType<typeof businessView>
  space: Space
  id: string
  question: string
  type: (s: string) => void
  submitted: string
  answer: (s: string) => void
  show: (item: Behavior, query?: string) => void
  create: (draft: Draft) => void
  busy: boolean
  inspect: (p: string) => void
}) {
  const repo = space.name
  const response = useMemo(
    () => submitted && answerQuestion(map, submitted, guide),
    [map, submitted, guide],
  )
  const plans = useMemo(
    () =>
      submitted && id !== 'demo' && response && response.tier === 'Not checked'
        ? buildQuestion(map, submitted)
        : [],
    [map, submitted, id, response],
  )
  // A suggested question should resolve to the intended operation in this
  // snapshot. Suppress prompts for inaccessible or ambiguous helpers.
  const suggestions = useMemo(() => {
    const found = new Set<string>()
    // A suggestion only opens the proposed scope. It cannot approve a
    // stand-in or make an unobserved amount look like a prior result.
    if (assistant && map.items.some((i) => /^(compute|calculate)(income)?tax$/i.test(i.name)))
      found.add('How much income tax on 50000?')
    for (const card of (guide.featured.length ? guide.featured : guide.cards).slice(0, 8)) {
      const example = id === 'demo' ? undefined : askable(card.item)
      if (example && buildQuestion(map, example).some((c) => c.item === card.item)) {
        found.add(example)
        if (found.size === 3) break
        continue
      }
      if (
        !card.item.approval &&
        guide.cards.some((c) => c.item.approval) &&
        authorization.test(card.heading)
      )
        continue
      const q = card.question
      if (q.length > 105 || card.weight < 0 || (!guide.featured.length && guide.approval.length))
        continue
      const answer = answerQuestion(map, q, guide)
      if (
        (answer.item === card.item || answer.checks?.some((check) => check.item === card.item)) &&
        answer.tier !== 'Not checked'
      )
        found.add(q)
      if (found.size === 3) break
    }
    if (
      found.size > 0 &&
      found.size < 3 &&
      guide.approval.length &&
      ![...found].some((q) => authorization.test(q))
    )
      found.add('Who can approve a request?')
    return [...found]
  }, [map, guide, id])
  const saved = submitted ? savedObservation(map, space.rules, submitted) : undefined
  const consult =
    assistant &&
    !saved &&
    eligibleQuestion(submitted) &&
    !!response &&
    response.tier === 'Not checked' &&
    !plans.length
  // Only link rules that apply to this specific example or bound.
  const matches =
    response && response.item && response.example
      ? commitments(
          response.item,
          space.rules,
          response.field
            ? { field: response.field, direction: response.direction }
            : { point: response.example },
        )
      : []
  const hasRule = matches.some((m) => (response && response.field ? !!m.rule.limit : !m.rule.limit))
  return (
    <section className="question">
      {assistant && (
        <small className="agentDisclosure">
          Personal Codex is on. Unanswered finance questions and selected public source excerpts go to
          your connected plan. Use sample inputs only.
        </small>
      )}
      <form
        onSubmit={(e) => {
          e.preventDefault()
          answer(question)
        }}
      >
        <textarea
          rows={1}
          aria-label="Ask about behavior"
          value={question}
          onKeyDown={(e) => {
            if (e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing) {
              e.preventDefault()
              if (question.trim()) e.currentTarget.form?.requestSubmit()
            }
          }}
          onChange={(e) => {
            type(e.target.value)
            // Avoid pairing a changed amount or qualifier with the previous answer.
            answer('')
          }}
          placeholder={
            guide.cards.length ? 'Ask about a result or a limit' : 'Ask where to look in this repository'
          }
          maxLength={180}
        />
        <button aria-label="Ask" className="ask" type="submit" disabled={!question.trim()}>
          Ask <ArrowRight />
        </button>
      </form>
      {!submitted &&
        (suggestions.length ? (
          <div className="suggestions" aria-label="Try a question">
            <h2>Try a question</h2>
            {suggestions.map((q) => (
              <button
                key={q}
                onClick={() => {
                  type(q)
                  answer(q)
                }}
              >
                {q}
                <CornerDownLeft />
              </button>
            ))}
          </div>
        ) : (
          <p className="askTip">
            No suggested questions for this revision.{' '}
            <a className="textLink" href={'#map/' + id}>
              Check the files on the map
            </a>
            .
          </p>
        ))}
      {consult && (
        <AgentReview
          key={JSON.stringify([id, map.updated, submitted])}
          map={map}
          id={id}
          question={submitted}
        />
      )}
      {saved ? (
        <SavedCase saved={saved} id={id} />
      ) : plans.length ? (
        <Clarify
          key={JSON.stringify([map.updated, submitted])}
          id={id}
          map={map}
          plans={plans}
          create={create}
          rules={space.rules}
        />
      ) : (
        response && (
          <Initial consult={consult}>
            <div className="answer" role="status">
              <span className={badge(response.tier)}>{response.tier}</span>
              <h2>{consult ? 'What the initial map could check' : response.text}</h2>
              {consult && <p className="answerScope">{response.text}</p>}
              {response.note && <p className="answerScope">{response.note}</p>}
              {response.paths || response.leads?.length ? (
                <Leads
                  paths={response.paths ?? []}
                  items={response.leads}
                  policy={authorization.test(submitted)}
                  {...{ map, repo, busy, inspect }}
                />
              ) : null}
              {response.item && response.rows && (
                <>
                  <CaseRows
                    item={response.item}
                    rows={response.rows}
                    rules={space.rules}
                    id={id}
                    protect={(start) => create({ item: response.item!, start })}
                  />
                  <Proof item={response.item} />
                </>
              )}
              {response.choices && (
                <div className="answerChoices">
                  {response.choices.slice(0, 12).map((item) => (
                    <button key={item.path + ':' + item.name} onClick={() => show(item, submitted)}>
                      <span>
                        <b>{guide.byItem.get(item)?.heading ?? item.label}</b>
                        {suggestion(submitted, item) && (
                          <strong className="checkAnother">
                            Try{' '}
                            {suggestion(submitted, item)!.value.toLocaleString('en-US', {
                              maximumFractionDigits: 8,
                            })}
                          </strong>
                        )}
                        <small>
                          {suggestion(submitted, item)
                            ? 'Review the inputs and run this calculation.'
                            : (guide.byItem.get(item)?.summary ?? item.path)}
                        </small>
                      </span>
                      <ChevronRight />
                    </button>
                  ))}
                  {response.choices.length > 12 && <p>Use Find behavior to narrow the list.</p>}
                </div>
              )}
              {response.checks && (
                <DecisionCases
                  checks={response.checks}
                  id={id}
                  rules={space.rules}
                  protect={(item, start) => create({ item, start })}
                />
              )}
              {response.item && !response.rows && !response.checks && (
                <>
                  {response.field && (
                    <p>
                      {scope(
                        response.item,
                        response.tier === 'Proven limit' ? response.field : undefined,
                      )}
                    </p>
                  )}
                  {response.item.omitted?.length && (
                    <p>{unsupportedCount(response.item.omitted.length)}</p>
                  )}
                  {response.alternatives && (
                    <div className="setupValues">
                      {response.alternatives.map((choice) => (
                        <button
                          key={choice.question}
                          onClick={() => {
                            type(choice.question)
                            answer(choice.question)
                          }}
                        >
                          <code>
                            {Object.entries(choice.row.input)
                              .map(
                                ([k, v]) =>
                                  readable(inputLabel(response.item!, k)) +
                                  ' ' +
                                  display(v, response.item!.unit),
                              )
                              .join(' · ')}
                          </code>
                          <span>
                            <ArrowRight />
                            {choice.result}
                          </span>
                        </button>
                      ))}
                      <small>Choose a row to see the full result and keep it as a rule.</small>
                    </div>
                  )}
                  {!!response.item.fixture?.steps && response.tier !== 'Not checked' && (
                    <CaseRows
                      item={response.item}
                      rows={response.item.examples}
                      rules={space.rules}
                      id={id}
                      protect={(start) => create({ item: response.item!, start })}
                    />
                  )}
                  {response.example && !response.item.fixture?.steps && (
                    <Values item={response.item} example={response.example} />
                  )}
                  <Proof
                    item={response.item}
                    field={response.tier === 'Proven limit' ? response.field : undefined}
                  />
                  {!response.item.fixture?.steps && <Commitments matches={matches} id={id} />}
                  {response.example &&
                    !response.item.fixture?.steps &&
                    !response.item.gap &&
                    !hasRule && (
                      <button
                        className="primary createRule"
                        onClick={() =>
                          create({
                            item: response.item!,
                            field: response.tier === 'Proven limit' ? response.field : undefined,
                            start: response.example,
                            trial: response.item?.additional?.includes(response.example!)
                              ? response.example
                              : undefined,
                          })
                        }
                      >
                        <BookOpen />
                        {response.field && response.tier !== 'Proven limit'
                          ? 'Protect this example only'
                          : 'Create rule'}
                      </button>
                    )}
                </>
              )}
            </div>
          </Initial>
        )
      )}
      {submitted && (
        <button
          className="link clearQuestion"
          onClick={() => {
            type('')
            answer('')
            document.querySelector<HTMLTextAreaElement>('.question textarea')?.focus()
          }}
        >
          Ask another question
        </button>
      )}
    </section>
  )
}

function Initial({ consult, children }: { consult: boolean; children: ReactNode }) {
  return consult ? (
    <details className="initialDetails">
      <summary>See the original map and other options</summary>
      {children}
    </details>
  ) : (
    children
  )
}
