;; A trait for the cases of tests/import (Clarity 1, deployed first).
(define-trait reader ((read (uint) (response uint uint))))
;; The same, under a name with a hyphen, which an import writes `read_twice` (step 17k).
(define-trait read-twice ((read (uint) (response uint uint))))
;; A method named like a primitive of Clarity 2 and later, `stx-account` (step 22l).
(define-trait account ((stx-account () (response bool uint))))
