(impl-trait .proposal-trait.proposal-trait)
(define-public (execute (sender principal))
  (begin
    (try! (contract-call? .executor-dao set-extensions
      (list { extension: .test-extension, enabled: true } { extension: .extension-trait, enabled: true })))
    (try! (contract-call? .executor-dao set-extension .extension-trait false))
    (print { bootstrapped-by: sender })
    (ok true)))
