export function requiredMessage(field: string): string {
    return `The ${field.replace(/_/g, ' ')} field is required.`;
}

export function validateRequired(form: any, fields: string[]): boolean {
    if (!form) return true;
    if (typeof form.clearErrors === 'function') form.clearErrors();
    const data = typeof form.getData === 'function' ? form.getData() : {};
    let ok = true;
    for (const field of fields) {
        const value = data?.[field];
        if (value === null || value === undefined || String(value).trim() === '') {
            if (typeof form.setError === 'function') {
                form.setError(field, requiredMessage(field));
            }
            ok = false;
        }
    }
    return ok;
}
