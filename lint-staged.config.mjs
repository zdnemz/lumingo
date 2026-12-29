// lint-staged: format only the staged files, before the checks in
// scripts/verify.sh run. See .husky/pre-commit.

export default {
  // The workspace edition is 2024; rustfmt defaults to 2015 without it.
  // skip_children: format only the file lint-staged passed, not its `mod`
  // children — a child rustfmt touched would not be restaged, so the commit
  // could stay unformatted while the working tree looks clean.
  "**/*.rs": "rustfmt --edition 2024 --config skip_children=true",
};
