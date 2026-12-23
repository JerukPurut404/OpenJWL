if questions == 0 { return ""; }
if settings.format == "Percentage" {
    return `Study progress · ${answered * 100 / questions}%`;
}
`${answered} of ${questions} answers completed`
