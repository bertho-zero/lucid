(impl-trait .reader-trait.reader)
(define-public (read (n uint)) (if (> n u100) (err u1) (ok n)))
