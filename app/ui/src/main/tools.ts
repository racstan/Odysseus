// How a tool step reads in the bubble. Pure, so it is tested without the shell.

/** The verb before a step's argument: "Running terminal", "Used the computer". */
export function toolVerb(name: string, ok: boolean | null, asking = false): string {
	if (name === "computer_use") return ok === null ? (asking ? "Wants to use the computer" : "Using the computer") : ok ? "Used the computer" : "Computer step failed";
	return `${ok === null ? (asking ? "Wants to run" : "Running") : ok ? "Ran" : "Failed"} ${name}`;
}
