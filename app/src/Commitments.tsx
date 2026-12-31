import type { Match } from '../engine/commitments.ts'
import { BookOpen, ChevronRight } from 'lucide-react'
export function Commitments({ matches, id }: { matches: Match[]; id: string }) {
  if (!matches.length) return null
  return (
    <div className="commitments">
      {matches.map(({ rule, requirement, conflict }) => (
        <a key={rule.id} className={conflict ? 'differs' : ''} href={'#rulebook/' + id + '/' + rule.id}>
          <BookOpen aria-hidden />
          <div>
            <small>
              {conflict
                ? 'Breaks an active rule'
                : conflict === false
                  ? 'Matches an active rule here'
                  : 'Active limit for this range'}{' '}
              · {rule.owner}
            </small>
            <strong>{requirement}</strong>
            <span>{rule.reason}</span>
          </div>
          <ChevronRight aria-hidden />
        </a>
      ))}
    </div>
  )
}
