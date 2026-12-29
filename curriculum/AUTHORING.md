# Writing a unit

The short version of the rules, for whoever writes or checks a unit. The schema
is [schema/unit.schema.json](schema/unit.schema.json), the model unit is
[examples/a1-u01.example.json](examples/a1-u01.example.json), and `content-cli`
checks what a program can check. This page holds the rest.

## Order of work

1. The syllabus of the level: `syllabus/<level>.json`, 30 entries. The owner
   reviews every entry.
2. Units, five at a time: `units/<level>/<unit id>.json`. The unit copies the
   title, the theme, the objectives, the grammar ids and the functions of its
   syllabus entry.
3. A critic who did not write the unit answers the ten questions below. Every
   finding is fixed or answered, and then `review_status` becomes
   `critic_passed`.
4. The owner reviews. Only the owner's review makes it `human_sampled` or
   `human_full`.

One commit for each unit, with the unit's id in the subject.

```sh
cargo run -p content-cli -- validate curriculum/units --curriculum-root curriculum
```

## Language

- Every sentence is written for this project. Nothing comes from a textbook, an
  exam, a website or a CEFR document. `cefr_scale_ref` holds the name of a scale
  and nothing else.
- Use only this unit's targets, the targets of earlier units, and words at or
  below the level. Grammar that the syllabus has not reached is allowed only as
  a fixed phrase that `grammar` lists.
- That holds for stems, options and dialogues too. Where a full question would
  need grammar that is still to come, write a sentence to complete.
- A real person would say every sentence. No sentence exists only to show a rule.
- At A1 and A2 the Indonesian text carries the explanation. The English version
  is very short and plain.

## Indonesian

- Natural standard Indonesian, friendly and polite. Speak to the learner as
  "kamu", as the app does. "Anda", "Bapak" and "Ibu" belong only in the
  translation of a line whose speaker would say them.
- Say what differs from Indonesian where that causes mistakes: the missing "am",
  the missing plural ending, the missing article.
- A gloss gives the meaning in this unit. Two common meanings are separated by a
  comma.
- No long dashes and no sales talk, in either language.

## People

- Names and places that a learner in Indonesia recognises, with international
  ones from A2 upward. Vary gender, age, region and work. No stereotypes, no real
  people, brands or parties.
- At A1 and A2, nothing distressing or divisive.
- A phone number is `555 01` and two digits, and an email address ends in
  `example.com`, so that neither can belong to a person.

## Parts of a unit, A1 to B1

| Part | At least |
|---|---|
| Activities | 14 |
| Listening | 2, one of them a `listening_set` |
| Reading | 2, one of them a `reading_set` |
| Speaking | `guided_speaking` and `roleplay` |
| Writing | `guided_writing` and one more |
| Grammar, vocabulary | 2 each |
| Pronunciation | 1 `read_aloud` or `minimal_pairs` |
| Checkpoint | 6 activities, one for each of the four skills. Speaking and writing are the productive tasks. |

Words at A1: a reading passage has 60 to 100, a listening set 25 to 60, and the
`at` answer of a writing task 8 to 40.

## Activities

- `mcq` and questions of a set: one option is right, and nobody could defend
  another. The wrong ones are mistakes that learners make. Spread the place of
  the right answer.
- `gap_fill`: only one answer is good. Every accepted form is listed.
- `reorder`: one natural order, and the tokens are not given in it.
- `match`: every right side fits one left side only.
- `error_correction`: one mistake, and every correct rewriting is listed.
- Comparison ignores case, the last `.`, `?` or `!`, and most short forms such as
  "I'm" for "I am". List the short and the full form anyway.
- A listening set uses a text that the unit does not show. The audio text is not
  a dialogue from the same unit.
- A reading passage is a small whole text of a known kind: a message, a notice, a
  form, a post. The questions ask what it means, not for a word seen in it.
- The three model answers differ clearly. `below` is a weak try, `at` meets the
  target with nothing extra, `above` goes beyond it.
- A writing task names a reader and a purpose. A roleplay gives the tutor a role
  and a way of speaking, and the learner goals that can be ticked off.
  The learner's role and the goals are bilingual; an English model sentence in a
  goal stays English in the Indonesian text. The learner never sees `tutor_role`.
- The app shows no pictures, so near and far, a place or an action must be clear
  from the words.
- Text that is spoken uses letters, digits and `. , ? ! ' -` only, and no short
  titles: `content-cli` refuses "Mr." and "Dr." there because a voice reads them
  badly. Write "Doctor Nanda", or keep the title for text that is read. A
  dialogue line at A1 has 12 words at most.
- An explanation says why, in one or two sentences.

## Provenance

`authored_by` is `Lumingo curriculum agent` for generated text, and
`authoring_model` is the exact model id. A new unit is `unreviewed` with
`content_version` `0.1.0`. `level_tag` comes from general knowledge until
`curriculum/data/` has a word list, and `notes` says so.

## Critic's questions

Each is answered yes or no, with a quote where something is wrong.

1. Can a learner at this level understand every English sentence in the
   presentation and the instructions?
2. Does any English sentence sound unnatural or made for a textbook?
3. Has every choice question exactly one answer that can be defended?
4. Has every gap exactly the listed answers and no other good one?
5. Do the three model answers differ clearly, and does `at` sit at the target?
6. Does the Indonesian read as if a native speaker wrote it?
7. Does any gloss mislead?
8. Does the unit use grammar that it has not introduced and does not list as a
   fixed phrase?
9. Is anything copied from a known textbook, exam or CEFR document?
10. Is anything culturally off, stereotyped or wrong for the level?
