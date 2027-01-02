import type { ComponentProps } from 'react'
import CommentMarkdown from '@/components/comment-markdown/CommentMarkdown'
import type { CommentMarkdownExtension } from '@/components/comment-markdown/CommentMarkdown'

// An agent writes this text, and it may hold what the agent read elsewhere. So it loads nothing, and nothing in it is hidden.
type Node = { type: string; value?: string; url?: string; children?: Node[]; position?: { start: { offset?: number }; end: { offset?: number } } }
type Source = { toString: () => string }

const text = (value: string): Node => ({ type: 'text', value })
const sourceOf = ({ position, value, url = '' }: Node, file: Source): string => (position ? String(file).slice(position.start.offset, position.end.offset) : (value ?? url))

const WRITTEN = ['image', 'imageReference', 'linkReference', 'footnoteReference']

/** HTML, comments, pictures and every link but one to https stand there as they were written. */
function showHidden() {
  const walk = (node: Node, file: Source): void => {
    node.children = node.children?.map((child) => {
      const block = ['root', 'blockquote', 'listItem'].includes(node.type)
      if (child.type === 'html') return block ? { type: 'paragraph', children: [text(sourceOf(child, file))] } : text(sourceOf(child, file))
      if (child.type === 'definition' || child.type === 'footnoteDefinition') return { type: 'paragraph', children: [text(sourceOf(child, file))] }
      if (WRITTEN.includes(child.type) || (child.type === 'link' && !/^https:\/\//i.test(child.url ?? ''))) return text(sourceOf(child, file))
      walk(child, file)
      return child
    })
  }
  return walk
}

/** An option is one line. What would become a list or a heading stays as it was written. */
const oneLine = () => (root: Node, file: Source): void => {
  if (root.children?.length !== 1 || root.children[0].type !== 'paragraph') root.children = [{ type: 'paragraph', children: [text(String(file))] }]
}

const Link = ({ href, children }: ComponentProps<'a'>) => <a href={href} title={href} target="_blank" rel="noopener noreferrer" className="underline underline-offset-2">{children}</a>
/** A tap on a button or an option must not open a link, so the address stands there in full. */
const Address = ({ href, children }: ComponentProps<'a'>) => <span>{children}{href !== String(children) ? ` (${href})` : ''}</span>

const extension = (more: CommentMarkdownExtension['remarkPlugins'], components: CommentMarkdownExtension['components']): CommentMarkdownExtension => ({
  remarkPlugins: [showHidden, ...more],
  sanitizeAttributes: {},
  components: { a: Link, ...components }
})
const WHOLE = extension([], {})
const LINE = extension([oneLine], { p: 'span' })
const LINE_IN_BUTTON = extension([oneLine], { p: 'span', a: Address })

export function QuestionText({ children }: { children: string }) {
  return <CommentMarkdown content={children} variant="document" extension={WHOLE} renderMermaid={false} singleTildeStrikethrough={false} className="text-sm leading-6" />
}

export function QuestionLine({ children, inButton = false }: { children: string; inButton?: boolean }) {
  return <CommentMarkdown content={children} extension={inButton ? LINE_IN_BUTTON : LINE} renderMermaid={false} singleTildeStrikethrough={false} className="[&_code]:text-[0.9em]" />
}
