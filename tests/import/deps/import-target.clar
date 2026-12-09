;; A contract that implements the trait of import-trait (Clarity 1).
(impl-trait .import-trait.reader)
(define-public (read (n uint)) (ok (+ n u1)))
(define-read-only (peek (n uint)) (* n u2))
